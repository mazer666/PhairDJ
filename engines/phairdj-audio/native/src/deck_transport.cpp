// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck_transport.cpp — Transport, cue points and loop region of a deck.
 *
 * These are the control-thread operations of a deck: they move the playhead
 * and describe where the playhead has to jump to.  The actual work happens
 * in the prefetch thread (see deck_prefetch.cpp), which picks the pending
 * seek up.
 */

#include "deck.hpp"

#include <algorithm>

namespace phairdj {

// ---------------------------------------------------------------------------
// Transport controls
// ---------------------------------------------------------------------------

void Deck::play() {
    // A brake that was interrupted must not slow the next playback down:
    // the ramp is reset before the deck starts.
    if (!state_.playing.load(std::memory_order_relaxed)) {
        platter_.request_reset();
    }
    state_.playing.store(true);
}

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
// Vinyl brake
// ---------------------------------------------------------------------------

bool Deck::start_vinyl_brake(uint32_t duration_ms) noexcept {
    // The length of the ramp is clamped to the accepted range.
    const uint32_t clamped_ms =
        std::clamp(duration_ms, defaults::BRAKE_MIN_MS, defaults::BRAKE_MAX_MS);

    const uint32_t rate = sample_rate_.load(std::memory_order_relaxed);
    const uint32_t frames =
        static_cast<uint32_t>(static_cast<uint64_t>(clamped_ms) * rate / 1000u);
    if (frames == 0) return false;

    // The signal fades out at the end of the ramp, so the pause that
    // follows the brake cannot click.  The fade never covers more than a
    // quarter of the ramp and never more than the configured maximum.
    const uint32_t max_fade = static_cast<uint32_t>(
        static_cast<uint64_t>(defaults::BRAKE_FADE_MAX_MS) * rate / 1000u);
    const uint32_t quarter = frames * defaults::BRAKE_FADE_MAX_SHARE_NUMERATOR /
                             defaults::BRAKE_FADE_MAX_SHARE_DENOMINATOR;
    const uint32_t fade = std::max(1u, std::min(max_fade, quarter));

    platter_.start_brake(frames, fade);
    return true;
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

} // namespace phairdj
