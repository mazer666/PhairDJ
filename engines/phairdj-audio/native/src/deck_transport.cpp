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

namespace phairdj {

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

} // namespace phairdj
