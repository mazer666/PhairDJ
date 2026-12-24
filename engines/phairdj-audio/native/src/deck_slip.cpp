// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck_slip.cpp — The slip mode of a deck.
 *
 * The slip mode keeps a second, hidden playhead next to the real one:
 *
 *   - While the slip mode is engaged the hidden playhead advances with the
 *     audible material and ignores every jump of the real playhead — a loop
 *     wrap, a hot cue or a seek.  It therefore shows where the track would
 *     be if the deck had never left the straight path.
 *   - Releasing the slip mode (or leaving a loop while the slip mode is
 *     engaged) snaps the real playhead to the hidden one, so the deck
 *     continues where the track would have been.
 *
 * The state changes are applied by the audio callback, so the control
 * thread never touches the playhead.  Everything in this file is
 * realtime-safe: no allocation, no lock, no system call.
 */

#include "deck.hpp"

namespace phairdj {

// ---------------------------------------------------------------------------
// Control API
// ---------------------------------------------------------------------------

void Deck::set_slip(bool enabled) noexcept {
    slip_requested_.store(enabled, std::memory_order_relaxed);
}

bool Deck::slip_enabled() const noexcept {
    return slip_requested_.load(std::memory_order_relaxed);
}

uint64_t Deck::slip_frame() const noexcept {
    return slip_frame_.load(std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Audio callback
// ---------------------------------------------------------------------------

void Deck::update_slip() noexcept {
    // The loop was left while the slip mode was engaged: the playhead snaps
    // back to the hidden playhead, so the deck continues where the track
    // would have been.
    if (slip_snap_pending_.exchange(false, std::memory_order_relaxed)) {
        if (slip_active_.load(std::memory_order_relaxed)) {
            snap_to_slip_frame();
        }
    }

    const bool requested = slip_requested_.load(std::memory_order_relaxed);
    const bool active    = slip_active_.load(std::memory_order_relaxed);

    if (requested == active) return;

    if (requested) {
        // The slip mode starts at the current playhead.
        slip_frame_.store(position_.load(std::memory_order_relaxed),
                          std::memory_order_relaxed);
        slip_active_.store(true, std::memory_order_relaxed);
        return;
    }

    // The slip mode is released: the playhead snaps back to the hidden
    // playhead.
    slip_active_.store(false, std::memory_order_relaxed);
    snap_to_slip_frame();
}

void Deck::advance_slip(uint64_t frames, uint64_t playhead) noexcept {
    if (slip_active_.load(std::memory_order_relaxed)) {
        // The hidden playhead follows the material and ignores the loop
        // wrap — that is the whole point of the slip mode.
        slip_frame_.fetch_add(frames, std::memory_order_relaxed);
    } else {
        // Without the slip mode the hidden playhead mirrors the real one.
        slip_frame_.store(playhead, std::memory_order_relaxed);
    }
}

void Deck::request_slip_snap() noexcept {
    slip_snap_pending_.store(true, std::memory_order_relaxed);
}

void Deck::drop_stale_material() noexcept {
    if (!drop_stale_frames_.load(std::memory_order_relaxed)) return;
    for (int i = 0; i < 4; ++i) {
        rings_[i].discard_until(rings_[i].write_index());
    }
}

void Deck::snap_to_slip_frame() noexcept {
    // Nothing to snap to when no file is loaded.
    if (!loaded_.load(std::memory_order_relaxed)) return;

    uint64_t target = slip_frame_.load(std::memory_order_relaxed);

    // The hidden playhead may point behind the end of the file (the track
    // was replaced while the slip mode was engaged), so the target is
    // clamped to the track.
    const uint64_t total = audio_info_.total_frames;
    if (total > 0 && target >= total) target = total - 1;

    // A loop that does not hold the target would pull the deck back into the
    // region on the next wrap, so the region is released.
    if (loop_enabled_.load(std::memory_order_relaxed)) {
        const uint64_t start = loop_start_.load(std::memory_order_relaxed);
        const uint64_t end   = loop_end_.load(std::memory_order_relaxed);
        if (target < start || target >= end) {
            loop_enabled_.store(false, std::memory_order_relaxed);
        }
    }

    // The playhead jumps to the target.  The material in the ring buffers
    // belongs to the old position: it is dropped, and the producer seeks the
    // decoder to the target and refills the buffers.
    position_.store(target, std::memory_order_relaxed);
    for (int i = 0; i < 4; ++i) rings_[i].discard();
    seek_target_.store(target, std::memory_order_relaxed);
    seek_pending_.store(true, std::memory_order_release);

    // Until the producer has seeked, every frame it decodes belongs to the
    // old position and must not be played.
    drop_stale_frames_.store(true, std::memory_order_release);

    // The deck starts over at the new position, so an empty buffer is no
    // underrun.
    primed_.store(false, std::memory_order_relaxed);
}

} // namespace phairdj
