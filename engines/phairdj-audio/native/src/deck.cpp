// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck.cpp — Deck implementation.
 *
 * Keeps a ring buffer prefilled from a background thread so the audio
 * callback never has to wait for disk I/O or decoding.
 */

#include "deck.hpp"

#include <algorithm>
#include <chrono>
#include <cstring>
#include <thread>
#include <vector>

namespace phairdj {

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

Deck::Deck() {
    for (int slot = 0; slot < defaults::CUE_SLOT_COUNT; ++slot) {
        cue_frames_[slot].store(0);
        cue_set_[slot].store(false);
    }
    chain_.configure(sample_rate_, smoothing_ms_);
}

Deck::~Deck() {
    // Signal the prefetch thread to stop and wait for it to exit.
    prefetch_run_.store(false);
    wake_prefetch();
    if (prefetch_thread_.joinable()) prefetch_thread_.join();
}

// ---------------------------------------------------------------------------
// Load
// ---------------------------------------------------------------------------

bool Deck::load(const std::string& path, uint32_t sample_rate) {
    // Stop the old prefetch thread before swapping the decoder.
    prefetch_run_.store(false);
    wake_prefetch();
    if (prefetch_thread_.joinable()) prefetch_thread_.join();

    // Open the new file.
    auto dec = Decoder::open(path, sample_rate);
    if (!dec) return false;

    // Replace the shared state while the audio callback is quiesced.
    acquire_exclusive();
    state_.playing.store(false);
    sample_rate_ = sample_rate;
    audio_info_  = dec->info();

    for (int i = 0; i < 4; ++i) {
        decoders_[i].reset();
        rings_[i].reset();
    }
    decoders_[0] = std::move(dec);

    position_.store(0);
    eof_.store(false);
    loaded_.store(true);
    has_stems_.store(false);
    primed_.store(false);
    underruns_.store(0);
    loop_start_.store(0, std::memory_order_relaxed);
    loop_end_.store(0, std::memory_order_relaxed);
    loop_enabled_.store(false, std::memory_order_relaxed);
    // A new track starts at the beginning; the hidden playhead of the slip
    // mode starts with it.
    slip_frame_.store(0, std::memory_order_relaxed);
    seek_pending_.store(false, std::memory_order_release);
    seek_target_.store(0, std::memory_order_relaxed);
    chain_.configure(sample_rate_, smoothing_ms_);
    // The time-stretcher holds frames of the previous track.
    stretcher_.reset();
    // Rings were reset while the callback was quiesced, so keep consumer in sync.
    consumer_generation_ = stream_generation_.load(std::memory_order_relaxed);
    release_exclusive();

    // Launch new prefetch thread.
    prefetch_run_.store(true);
    prefetch_thread_ = std::thread(&Deck::prefetch_loop, this);

    return true;
}

bool Deck::load_stems(const std::string& path_main,
                      const std::string& path_v,
                      const std::string& path_d,
                      const std::string& path_b,
                      const std::string& path_o,
                      uint32_t sample_rate) {
    (void)path_main;
    prefetch_run_.store(false);
    wake_prefetch();
    if (prefetch_thread_.joinable()) prefetch_thread_.join();

    auto dec_v = Decoder::open(path_v, sample_rate);
    auto dec_d = Decoder::open(path_d, sample_rate);
    auto dec_b = Decoder::open(path_b, sample_rate);
    auto dec_o = Decoder::open(path_o, sample_rate);

    if (!dec_v || !dec_d || !dec_b || !dec_o) {
        // Do NOT silently fall back to normal load — the caller must know
        // that stems failed so the UI can disable the stem faders.
        return false;
    }

    // Replace the shared state while the audio callback is quiesced.
    acquire_exclusive();
    state_.playing.store(false);
    sample_rate_ = sample_rate;
    audio_info_  = dec_v->info(); // Use vocals info as reference
    for (int i = 0; i < 4; ++i) {
        decoders_[i].reset();
        rings_[i].reset();
    }
    decoders_[0] = std::move(dec_v);
    decoders_[1] = std::move(dec_d);
    decoders_[2] = std::move(dec_b);
    decoders_[3] = std::move(dec_o);

    position_.store(0);
    eof_.store(false);
    loaded_.store(true);
    has_stems_.store(true);
    primed_.store(false);
    underruns_.store(0);
    loop_start_.store(0, std::memory_order_relaxed);
    loop_end_.store(0, std::memory_order_relaxed);
    loop_enabled_.store(false, std::memory_order_relaxed);
    // A new track starts at the beginning; the hidden playhead of the slip
    // mode starts with it.
    slip_frame_.store(0, std::memory_order_relaxed);
    seek_pending_.store(false, std::memory_order_release);
    seek_target_.store(0, std::memory_order_relaxed);
    chain_.configure(sample_rate_, smoothing_ms_);
    // The time-stretcher holds frames of the previous track.
    stretcher_.reset();
    consumer_generation_ = stream_generation_.load(std::memory_order_relaxed);
    release_exclusive();

    prefetch_run_.store(true);
    prefetch_thread_ = std::thread(&Deck::prefetch_loop, this);

    return true;
}

// ---------------------------------------------------------------------------
// Transport controls
// ---------------------------------------------------------------------------

void Deck::play()  { state_.playing.store(true);  }
void Deck::pause() { state_.playing.store(false); }

void Deck::seek(uint64_t frame) {
    seek_target_.store(frame);
    seek_pending_.store(true);
    wake_prefetch();
}

uint64_t Deck::position() const { return position_.load(); }

const AudioInfo* Deck::audio_info() const {
    return loaded_.load() ? &audio_info_ : nullptr;
}

// ---------------------------------------------------------------------------
// Cue points
// ---------------------------------------------------------------------------

bool Deck::set_cue(int slot, uint64_t frame) noexcept {
    if (slot < 0 || slot >= defaults::CUE_SLOT_COUNT) return false;
    cue_frames_[slot].store(frame, std::memory_order_relaxed);
    cue_set_[slot].store(true, std::memory_order_relaxed);
    return true;
}

bool Deck::clear_cue(int slot) noexcept {
    if (slot < 0 || slot >= defaults::CUE_SLOT_COUNT) return false;
    cue_set_[slot].store(false, std::memory_order_relaxed);
    cue_frames_[slot].store(0, std::memory_order_relaxed);
    return true;
}

bool Deck::has_cue(int slot) const noexcept {
    if (slot < 0 || slot >= defaults::CUE_SLOT_COUNT) return false;
    return cue_set_[slot].load(std::memory_order_relaxed);
}

uint64_t Deck::cue_frame(int slot) const noexcept {
    if (slot < 0 || slot >= defaults::CUE_SLOT_COUNT) return 0;
    return cue_frames_[slot].load(std::memory_order_relaxed);
}

bool Deck::jump_to_cue(int slot) {
    if (!has_cue(slot)) return false;
    seek(cue_frame(slot));
    return true;
}

// ---------------------------------------------------------------------------
// Loop region
// ---------------------------------------------------------------------------

bool Deck::set_loop(uint64_t start_frame, uint64_t end_frame, bool enabled) {
    // A region of zero (or negative) length is refused.
    if (end_frame <= start_frame) return false;

    loop_start_.store(start_frame, std::memory_order_relaxed);
    loop_end_.store(end_frame, std::memory_order_relaxed);

    if (!enabled) {
        clear_loop();
        return true;
    }

    loop_enabled_.store(true, std::memory_order_relaxed);
    // Anchor the deck at the in-point so the region is entered from its
    // beginning and the producer and the consumer stay aligned.
    seek(start_frame);
    return true;
}

void Deck::clear_loop() {
    loop_enabled_.store(false, std::memory_order_relaxed);

    // While the slip mode is engaged the playhead snaps back to the hidden
    // playhead, so the deck continues where the track would have been.  The
    // snap itself happens in the audio callback.
    if (slip_enabled()) {
        request_slip_snap();
        return;
    }

    // Re-align the producer with the position the consumer has reached.
    if (loaded_.load()) seek(position_.load());
}

bool     Deck::loop_enabled() const noexcept { return loop_enabled_.load(std::memory_order_relaxed); }
uint64_t Deck::loop_start()   const noexcept { return loop_start_.load(std::memory_order_relaxed);   }
uint64_t Deck::loop_end()     const noexcept { return loop_end_.load(std::memory_order_relaxed);     }

// ---------------------------------------------------------------------------
// Audio callback — mix_into  (realtime-safe)
// ---------------------------------------------------------------------------

uint32_t Deck::mix_into(float* out, uint32_t frames, float* pre_fader_out) noexcept {
    // The pre-fader tap starts silent.  The deck can deliver at most
    // SCRATCH_FRAMES frames, so the buffer is cleared up to that limit; the
    // frames the deck cannot deliver therefore read as silence.
    if (pre_fader_out != nullptr) {
        const uint32_t tap_frames = std::min(frames, SCRATCH_FRAMES);
        std::memset(pre_fader_out, 0,
                    static_cast<std::size_t>(tap_frames) * 2 * sizeof(float));
    }

    // Enter the shared-state region.  While the control thread replaces the
    // decoders the deck stays silent for this block — the audio callback
    // never waits and never takes a lock.
    if (!enter_shared_region()) return 0;

    // The region is left on every exit path.
    struct RegionGuard {
        const Deck* deck;
        ~RegionGuard() { deck->leave_shared_region(); }
    } guard{this};

    // Drop the frames the producer buffered before a seek or a load: they
    // belong to a different part of the track.
    const uint64_t generation = stream_generation_.load(std::memory_order_acquire);
    if (generation != consumer_generation_) {
        for (int i = 0; i < 4; ++i) rings_[i].discard();
        consumer_generation_ = generation;
        stretcher_.reset();
    }

    // The key lock was toggled: the time-stretcher holds frames of the
    // previous mode and has to start over.  The reset happens here, in the
    // audio callback, so the control thread never touches the stretcher.
    if (key_lock_reset_pending_.exchange(false, std::memory_order_relaxed)) {
        stretcher_.reset();
    }

    // The slip mode is applied here, in the audio callback, so the control
    // thread never touches the playhead.
    update_slip();
    drop_stale_material();

    if (!state_.playing.load()) return 0;

    const float pitch = state_.pitch.load();

    // Fast path: no resampling when pitch is within 0.1 % of unity.
    if (pitch >= 0.999f && pitch <= 1.001f) {
        const uint32_t to_read = std::min(frames, SCRATCH_FRAMES);

        std::size_t available = to_read * 2;
        for (int i = 0; i < 4; ++i) {
            if (decoders_[i]) available = std::min(available, rings_[i].read_available());
        }
        const uint32_t frames_got = static_cast<uint32_t>(available) / 2;
        if (frames_got == 0) {
            if (eof_.load()) {
                // End of the file and the buffer is empty: the deck stops.
                state_.playing.store(false);
            } else if (primed_.load(std::memory_order_relaxed)) {
                underruns_.fetch_add(1, std::memory_order_relaxed);
            }
            return 0;
        }
        primed_.store(true, std::memory_order_relaxed);

        std::fill_n(scratch_, frames_got * 2, 0.0f);
        for (int s = 0; s < 4; ++s) {
            if (decoders_[s]) {
                rings_[s].pop(stem_scratch_, frames_got * 2);
                const float sg = has_stems_.load() ? state_.stem_gain[s].load() : 1.0f;
                for (uint32_t i = 0; i < frames_got * 2; ++i) {
                    scratch_[i] += stem_scratch_[i] * sg;
                }
            }
        }

        for (uint32_t i = 0; i < frames_got * 2; ++i) {
            out[i] += scratch_[i];
        }
        advance_position(frames_got);
        // Equaliser, filter and channel fader run on the deck output.
        chain_.process(out, frames_got, pre_fader_out);
        return frames_got;
    }

    // Key-lock path: the tempo changes, the pitch does not (DECK-006).
    if (state_.key_lock.load(std::memory_order_relaxed)) {
        return mix_into_key_locked(out, frames, pre_fader_out);
    }

    // Resampling path: consume `pitch * frames` input frames from the ring
    // buffer, then linearly interpolate them to produce exactly `frames`
    // output frames.  This changes playback speed (and pitch, vinyl-style).
    //
    // pitch > 1.0 → faster (consumes more content per output frame)
    // pitch < 1.0 → slower (consumes fewer content frames per output frame)
    const uint32_t input_frames = std::min(
        static_cast<uint32_t>(static_cast<float>(frames) * pitch + 0.5f),
        SCRATCH_FRAMES);

    std::size_t available = input_frames * 2;
    for (int i = 0; i < 4; ++i) {
        if (decoders_[i]) available = std::min(available, rings_[i].read_available());
    }
    const uint32_t got_frames = static_cast<uint32_t>(available) / 2;
    if (got_frames == 0) {
        if (eof_.load()) {
            state_.playing.store(false);
        } else if (primed_.load(std::memory_order_relaxed)) {
            underruns_.fetch_add(1, std::memory_order_relaxed);
        }
        return 0;
    }
    primed_.store(true, std::memory_order_relaxed);

    std::fill_n(scratch_, got_frames * 2, 0.0f);
    for (int s = 0; s < 4; ++s) {
        if (decoders_[s]) {
            rings_[s].pop(stem_scratch_, got_frames * 2);
            const float sg = has_stems_.load() ? state_.stem_gain[s].load() : 1.0f;
            for (uint32_t i = 0; i < got_frames * 2; ++i) {
                scratch_[i] += stem_scratch_[i] * sg;
            }
        }
    }

    // Derive the actual output count from what we really got.
    const uint32_t out_frames = std::min(
        static_cast<uint32_t>(static_cast<float>(got_frames) / pitch + 0.5f),
        frames);
    if (out_frames == 0) return 0;

    // Linear interpolation: map each output frame back to a fractional
    // input position and blend between the two surrounding samples.
    const float step = static_cast<float>(got_frames) / static_cast<float>(out_frames);
    float src = 0.0f;
    for (uint32_t i = 0; i < out_frames; ++i, src += step) {
        const uint32_t lo   = static_cast<uint32_t>(src);
        const float    frac = src - static_cast<float>(lo);
        const uint32_t hi   = std::min(lo + 1u, got_frames - 1u);
        // Left channel
        out[i * 2]     += (scratch_[lo * 2]     * (1.0f - frac)
                         + scratch_[hi * 2]     * frac);
        // Right channel
        out[i * 2 + 1] += (scratch_[lo * 2 + 1] * (1.0f - frac)
                         + scratch_[hi * 2 + 1] * frac);
    }

    // Position advances by the number of content frames we consumed.
    advance_position(got_frames);
    chain_.process(out, out_frames, pre_fader_out);
    return out_frames;
}

// ---------------------------------------------------------------------------
// Key lock / master tempo  (DECK-006)
// ---------------------------------------------------------------------------

uint32_t Deck::mix_into_key_locked(float* out, uint32_t frames,
                                    float* pre_fader_out) noexcept {
    // The stretcher works with the current tempo ratio; it reads that many
    // source frames per output frame and rebuilds them overlap-add, so the
    // tempo changes while the pitch stays where it was.
    stretcher_.set_ratio(state_.pitch.load());

    const uint32_t want = std::min(frames, SCRATCH_FRAMES);
    uint32_t produced = 0;

    while (produced < want) {
        // Feed the stretcher with the source frames the next grain needs.
        uint32_t missing = stretcher_.missing_input();
        while (missing > 0) {
            const uint32_t pulled = pull_source_frames(missing);
            if (pulled == 0) break;   // the source buffers hold nothing more
            missing = stretcher_.missing_input();
        }

        const uint32_t got = stretcher_.process(stretch_scratch_, want - produced);
        if (got == 0) break;   // not enough source material for another grain

        for (uint32_t i = 0; i < got * 2; ++i) {
            out[produced * 2 + i] += stretch_scratch_[i];
        }
        produced += got;
    }

    if (produced == 0) {
        if (eof_.load()) {
            // End of the file and nothing left to stretch: the deck stops.
            state_.playing.store(false);
        } else if (primed_.load(std::memory_order_relaxed)) {
            underruns_.fetch_add(1, std::memory_order_relaxed);
        }
        return 0;
    }

    primed_.store(true, std::memory_order_relaxed);

    // Equaliser, filter and channel fader run on the deck output.
    chain_.process(out, produced, pre_fader_out);
    return produced;
}

uint32_t Deck::pull_source_frames(uint32_t wanted) noexcept {
    if (wanted == 0) return 0;

    // How much material the ring buffers hold.
    std::size_t available = wanted;
    for (int i = 0; i < 4; ++i) {
        if (decoders_[i]) available = std::min(available, rings_[i].read_available() / 2);
    }

    const uint32_t take = static_cast<uint32_t>(std::min<std::size_t>(
        available,
        std::min<std::size_t>(stretcher_.free_input_frames(), SCRATCH_FRAMES)));
    if (take == 0) return 0;

    // Mix the stems of the taken frames into one stereo stream.
    std::fill_n(scratch_, take * 2, 0.0f);
    for (int s = 0; s < 4; ++s) {
        if (!decoders_[s]) continue;
        rings_[s].pop(stem_scratch_, take * 2);
        const float sg = has_stems_.load() ? state_.stem_gain[s].load() : 1.0f;
        for (uint32_t i = 0; i < take * 2; ++i) {
            scratch_[i] += stem_scratch_[i] * sg;
        }
    }

    const uint32_t pushed = stretcher_.push(scratch_, take);
    // The position follows the source material that left the buffers.
    advance_position(pushed);
    return pushed;
}

void Deck::advance_position(uint64_t frames) noexcept {
    uint64_t next = position_.load(std::memory_order_relaxed) + frames;
    if (loop_enabled_.load(std::memory_order_relaxed)) {
        const uint64_t start = loop_start_.load(std::memory_order_relaxed);
        const uint64_t end   = loop_end_.load(std::memory_order_relaxed);
        if (end > start && next >= end) {
            // The region repeats: wrap back to the in-point.  The modulo
            // keeps the position exact when a block is longer than the
            // region.
            const uint64_t region = end - start;
            next = start + ((next - end) % region);
        }
    }
    position_.store(next, std::memory_order_relaxed);

    // The hidden playhead of the slip mode follows the material; it ignores
    // the wrap above.
    advance_slip(frames, next);
}

// ---------------------------------------------------------------------------
// Prefetch thread
// ---------------------------------------------------------------------------

void Deck::prefetch_loop() {
    // Buffer we decode into (on heap — fine since this is not the RT thread).
    constexpr uint32_t CHUNK = 2048;   // frames per decode call
    std::vector<float> buf(CHUNK * 2);

    while (prefetch_run_.load()) {
        // Handle pending seek.  Quiesce the consumer while resetting rings so
        // pre-seek frames are dropped cleanly without discarding post-seek frames.
        if (seek_pending_.load(std::memory_order_acquire)) {
            acquire_exclusive();
            seek_pending_.store(false, std::memory_order_release);
            const uint64_t target = seek_target_.load(std::memory_order_acquire);
            for (int i = 0; i < 4; ++i) {
                rings_[i].reset();
                if (decoders_[i]) {
                    decoders_[i]->seek_to(target);
                }
            }
            position_.store(target, std::memory_order_relaxed);
            eof_.store(false, std::memory_order_relaxed);
            // The time-stretcher holds frames of the old position.
            stretcher_.reset();
            // The decoder is at the new position, so the material the
            // consumer drops as stale is no longer stale.
            drop_stale_frames_.store(false, std::memory_order_release);
            consumer_generation_ = stream_generation_.load(std::memory_order_relaxed);
            release_exclusive();
        }

        // Fill the ring buffers up to 75 % capacity.
        if (!eof_.load(std::memory_order_relaxed)) {
            bool any_eof = false;
            for (int i = 0; i < 4; ++i) {
                for (;;) {
                    // One chunk per region: the control thread stays
                    // responsive while the producer decodes.
                    if (!enter_shared_region()) break;
                    bool more = false;
                    if (decoders_[i] && !eof_.load(std::memory_order_relaxed) &&
                        rings_[i].write_available() > CHUNK * 2) {
                        uint32_t want = CHUNK;

                        // Inside an active loop the decoder never reads past the
                        // out-point; it returns to the in-point instead.
                        const uint64_t loop_start = loop_start_.load(std::memory_order_relaxed);
                        const uint64_t loop_end   = loop_end_.load(std::memory_order_relaxed);
                        if (loop_enabled_.load(std::memory_order_relaxed) && loop_end > loop_start) {
                            uint64_t pos = decoders_[i]->position();
                            if (pos >= loop_end) {
                                decoders_[i]->seek_to(loop_start);
                                pos = loop_start;
                            }
                            const uint64_t room = loop_end - pos;
                            if (room < want) want = static_cast<uint32_t>(room);
                        }

                        if (want > 0) {
                            uint32_t got = 0;
                            const auto res = decoders_[i]->read_frames(buf.data(), want, got);
                            if (got > 0) {
                                rings_[i].push(buf.data(), got * 2);
                            }
                            if (res == DecodeResult::EndOfFile) {
                                any_eof = true;
                            } else if (res == DecodeResult::Ok) {
                                more = true;
                            }
                        }
                    }
                    leave_shared_region();
                    if (!more) break;
                }
            }
            if (any_eof) {
                // The file is fully decoded; the consumer still has the
                // buffered audio and stops the deck when it runs dry.
                eof_.store(true, std::memory_order_relaxed);
            }
        }

        // Sleep until woken or the refresh interval is over.
        //
        // A playing deck whose buffers are running low is refilled within
        // 2 ms: an offline render consumes the buffer far faster than the
        // real time, and a producer that sleeps 20 ms would starve it.
        // A deck that is not playing may sleep the full 20 ms, because
        // nothing consumes the buffer.
        {
            const auto timeout = prefetch_sleep_time();
            std::unique_lock<std::mutex> lock(prefetch_mutex_);
            prefetch_cv_.wait_for(lock, timeout,
                [this] {
                    if (!prefetch_run_.load() || seek_pending_.load()) return true;
                    // Wake if any active decoder needs filling
                    for (int i = 0; i < 4; ++i) {
                        if (decoders_[i] && rings_[i].write_available() > DECK_RING_CAP / 2) return true;
                    }
                    return false;
                });
        }
    }
}

// ---------------------------------------------------------------------------
// Prefetch timing
// ---------------------------------------------------------------------------

std::chrono::milliseconds Deck::prefetch_sleep_time() const {
    // The refresh interval of an idle deck.
    constexpr auto IDLE = std::chrono::milliseconds(20);
    // The refresh interval of a playing deck whose buffers run low.
    constexpr auto HURRY = std::chrono::milliseconds(2);

    if (!state_.playing.load(std::memory_order_relaxed)) return IDLE;

    // How full the buffers are: the level of the ring buffers in frames.
    std::size_t level = 0;
    bool found = false;
    for (int i = 0; i < 4; ++i) {
        if (!decoders_[i]) continue;
        const std::size_t frames = rings_[i].read_available() / 2;
        level = found ? std::min(level, frames) : frames;
        found = true;
    }
    if (!found) return IDLE;   // no decoder: nothing to fill

    // Below half of the capacity the buffer has room for more material:
    // the producer refills it quickly, so the consumer never runs dry.
    const std::size_t half = DECK_RING_CAP / 4;   // frames, two channels
    return (level < half) ? HURRY : IDLE;
}

// ---------------------------------------------------------------------------
// Cross-thread access control  (lock-free)
// ---------------------------------------------------------------------------

bool Deck::enter_shared_region() const noexcept {
    // Dekker handshake with the control thread: either it sees this
    // counter and waits, or this thread sees the flag and backs out.
    users_.fetch_add(1, std::memory_order_seq_cst);
    if (exclusive_.load(std::memory_order_seq_cst)) {
        users_.fetch_sub(1, std::memory_order_seq_cst);
        return false;
    }
    return true;
}

void Deck::leave_shared_region() const noexcept {
    users_.fetch_sub(1, std::memory_order_seq_cst);
}

void Deck::acquire_exclusive() const noexcept {
    exclusive_.store(true, std::memory_order_seq_cst);
    while (users_.load(std::memory_order_seq_cst) != 0) {
        std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
}

void Deck::release_exclusive() const noexcept {
    exclusive_.store(false, std::memory_order_seq_cst);
}

void Deck::wake_prefetch() {
    std::lock_guard<std::mutex> lock(prefetch_mutex_);
    prefetch_cv_.notify_one();
}

// ---------------------------------------------------------------------------
// Control-thread helper
// ---------------------------------------------------------------------------

bool Deck::wait_until_buffered(uint32_t frames, uint32_t timeout_ms) const {
    const auto deadline =
        std::chrono::steady_clock::now() + std::chrono::milliseconds(timeout_ms);
    const std::size_t needed = static_cast<std::size_t>(frames) * 2;
    while (std::chrono::steady_clock::now() < deadline) {
        std::size_t available = 0;
        if (enter_shared_region()) {
            for (int i = 0; i < 4; ++i) {
                if (decoders_[i]) available += rings_[i].read_available();
            }
            leave_shared_region();
        }
        if (available >= needed) return true;
        std::this_thread::sleep_for(std::chrono::milliseconds(2));
    }
    return false;
}

} // namespace phairdj
