// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck.cpp — Deck implementation: lifecycle, loading and the audio callback.
 *
 * Keeps a ring buffer prefilled from a background thread so the audio
 * callback never has to wait for disk I/O or decoding.
 *
 * The remaining parts of a deck live in their own translation units:
 *   deck_transport.cpp — transport, cue points and loop region.
 *   deck_prefetch.cpp  — the prefetch thread and its timing.
 */

#include "deck.hpp"

#include <algorithm>
#include <chrono>
#include <cstring>
#include <thread>

namespace phairdj {

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

Deck::Deck() {
    for (int slot = 0; slot < defaults::CUE_SLOT_COUNT; ++slot) {
        cue_frames_[slot].store(0);
        cue_set_[slot].store(false);
    }
    chain_.configure(sample_rate_.load(std::memory_order_relaxed), smoothing_ms_);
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
    sample_rate_.store(sample_rate, std::memory_order_relaxed);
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
    chain_.configure(sample_rate_.load(std::memory_order_relaxed), smoothing_ms_);
    // The time-stretcher holds frames of the previous track.
    stretcher_.reset();
    // Rings were reset while the callback was quiesced, so keep consumer in sync.
    consumer_generation_ = stream_generation_.load(std::memory_order_relaxed);
    release_exclusive();
    // A brake of the old track must not slow the new one down.
    platter_.request_reset();
    platter_.clear_request();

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
    sample_rate_.store(sample_rate, std::memory_order_relaxed);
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
    chain_.configure(sample_rate_.load(std::memory_order_relaxed), smoothing_ms_);
    // The time-stretcher holds frames of the previous track.
    stretcher_.reset();
    consumer_generation_ = stream_generation_.load(std::memory_order_relaxed);
    release_exclusive();
    // A brake of the old track must not slow the new one down.
    platter_.request_reset();
    platter_.clear_request();

    prefetch_run_.store(true);
    prefetch_thread_ = std::thread(&Deck::prefetch_loop, this);

    return true;
}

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

    // A pending brake request and a pending reset of the ramp are picked up
    // here, in the audio callback.  The call happens even while the deck is
    // paused, so a reset never waits for the next playback.
    platter_.begin_ramp();

    if (!state_.playing.load()) return 0;

    const float pitch = state_.pitch.load();

    // The jog bend multiplies the effective playback speed of the deck; the
    // tempo ratio of the user keeps its value.
    const float base_rate = pitch * platter_.bend();
    const bool braking = platter_.braking();

    // Fast path: no resampling when the effective speed is within 0.1 % of
    // unity.
    if (!braking && base_rate >= 0.999f && base_rate <= 1.001f) {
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
    // While the vinyl brake runs the deck plays vinyl-style: the brake is a
    // platter effect, so the speed and the pitch change together.
    if (state_.key_lock.load(std::memory_order_relaxed) && !braking) {
        return mix_into_key_locked(out, frames, pre_fader_out);
    }

    // Resampling path: consume `base_rate` input frames per output frame
    // and interpolate them.  This changes the playback speed (and pitch,
    // vinyl-style).
    //
    // base_rate > 1.0 → faster (consumes more content per output frame)
    // base_rate < 1.0 → slower (consumes fewer content frames per output frame)
    const uint32_t input_frames = std::min(
        static_cast<uint32_t>(static_cast<float>(frames) * base_rate + 0.5f),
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

    // Derive the actual output count from what we really got.  While the
    // brake runs the speed falls from frame to frame, so the frames are
    // mixed one by one.
    const uint32_t out_frames = braking
        ? mix_braking_frames(out, frames, got_frames, base_rate)
        : mix_constant_rate(out, frames, got_frames, base_rate);
    if (out_frames == 0) return 0;

    // Position advances by the number of content frames we consumed.
    advance_position(got_frames);
    chain_.process(out, out_frames, pre_fader_out);

    // The brake reached its end: the deck pauses.  The ramp is reset, so
    // the next play starts at the normal speed again.
    if (platter_.finished()) state_.playing.store(false, std::memory_order_relaxed);

    return out_frames;
}

// ---------------------------------------------------------------------------
// The interpolation of the resampling path
// ---------------------------------------------------------------------------

uint32_t Deck::mix_constant_rate(float* out, uint32_t frames, uint32_t got_frames,
                                  float base_rate) noexcept {
    // The deck produces exactly as many output frames as it has material
    // for; the rest of the block stays silent.
    const uint32_t out_frames = std::min(
        static_cast<uint32_t>(static_cast<float>(got_frames) / base_rate + 0.5f),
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
    return out_frames;
}

uint32_t Deck::mix_braking_frames(float* out, uint32_t frames, uint32_t got_frames,
                                   float base_rate) noexcept {
    // The brake changes the speed from frame to frame, so the position in
    // the source material is advanced frame by frame instead of block by
    // block.
    double src = 0.0;
    uint32_t produced = 0;
    for (uint32_t i = 0; i < frames; ++i) {
        const PlatterControl::RampStep step = platter_.next_step();
        const float rate = base_rate * step.speed;
        if (rate <= 0.0f) break;   // the brake reached the end of its ramp

        const uint32_t lo = static_cast<uint32_t>(src);
        if (lo + 1u >= got_frames) break;   // no more material to interpolate
        const float  frac = static_cast<float>(src - static_cast<double>(lo));
        const uint32_t hi  = lo + 1u;

        // The gain of the frame comes from the ramp: the signal fades out
        // at the end of the ramp, so the pause that follows cannot click.
        out[produced * 2]     += ((scratch_[lo * 2]     * (1.0f - frac)
                                 + scratch_[hi * 2]     * frac) * step.gain);
        out[produced * 2 + 1] += ((scratch_[lo * 2 + 1] * (1.0f - frac)
                                 + scratch_[hi * 2 + 1] * frac) * step.gain);

        src += static_cast<double>(rate);
        produced++;
    }
    return produced;
}

// ---------------------------------------------------------------------------
// Key lock / master tempo  (DECK-006)
// ---------------------------------------------------------------------------

uint32_t Deck::mix_into_key_locked(float* out, uint32_t frames,
                                    float* pre_fader_out) noexcept {
    // The stretcher works with the current tempo ratio; it reads that many
    // source frames per output frame and rebuilds them overlap-add, so the
    // tempo changes while the pitch stays where it was.  The jog bend
    // multiplies that ratio: the platter bends the tempo while it is
    // touched, and the key of the track survives it.
    stretcher_.set_ratio(state_.pitch.load() * platter_.bend());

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
