// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck_prefetch.cpp — The prefetch thread of a deck.
 *
 * The thread decodes the material ahead of the audio callback and keeps the
 * ring buffers filled.  It also executes the pending seek, so that the
 * decoder and the consumer stay aligned.
 *
 * The thread is not a realtime thread: it may sleep, lock and allocate.
 */

#include "deck.hpp"

#include <algorithm>
#include <chrono>
#include <vector>

namespace phairdj {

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

} // namespace phairdj
