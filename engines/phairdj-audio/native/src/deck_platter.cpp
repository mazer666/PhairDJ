// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck_platter.cpp — The jog bend and the vinyl brake of a deck.
 *
 * The implementation is free of allocation, of locks and of system calls,
 * because the ramp is advanced by the audio callback.
 */

#include "deck_platter.hpp"

#include <algorithm>

namespace phairdj {

// ---------------------------------------------------------------------------
// Jog bend
// ---------------------------------------------------------------------------

void PlatterControl::set_bend(float ratio) noexcept {
    // A NaN would poison the speed of the deck, so it is refused.
    if (ratio != ratio) {
        bend_.store(defaults::JOG_BEND_DEFAULT, std::memory_order_relaxed);
        return;
    }
    const float clamped = std::clamp(ratio, defaults::JOG_BEND_MIN,
                                     defaults::JOG_BEND_MAX);
    bend_.store(clamped, std::memory_order_relaxed);
}

float PlatterControl::bend() const noexcept {
    return bend_.load(std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Vinyl brake
// ---------------------------------------------------------------------------

void PlatterControl::start_brake(uint32_t frames, uint32_t fade_frames) noexcept {
    brake_request_frames_.store(frames, std::memory_order_relaxed);
    brake_request_fade_frames_.store(fade_frames, std::memory_order_relaxed);
    brake_requested_.store(true, std::memory_order_release);
}

void PlatterControl::request_reset() noexcept {
    brake_reset_pending_.store(true, std::memory_order_relaxed);
}

void PlatterControl::clear_request() noexcept {
    brake_requested_.store(false, std::memory_order_release);
}

bool PlatterControl::begin_ramp() noexcept {
    // A reset comes first: the deck starts playing, so no ramp may survive.
    if (brake_reset_pending_.exchange(false, std::memory_order_relaxed)) {
        brake_running_ = false;
        brake_finished_ = false;
        brake_total_frames_ = 0;
        brake_fade_frames_ = 0;
        brake_done_frames_ = 0;
    }

    if (!brake_requested_.exchange(false, std::memory_order_acquire)) {
        return brake_running_;
    }

    const uint32_t frames = brake_request_frames_.load(std::memory_order_relaxed);
    if (frames == 0) return brake_running_;

    brake_total_frames_ = frames;
    brake_fade_frames_ = std::min(brake_request_fade_frames_.load(std::memory_order_relaxed),
                                  frames);
    brake_done_frames_ = 0;
    brake_finished_ = false;
    brake_running_ = true;
    return true;
}

PlatterControl::RampStep PlatterControl::next_step() noexcept {
    if (!brake_running_) return RampStep{1.0f, 1.0f};

    const uint32_t done = brake_done_frames_;
    const uint32_t total = brake_total_frames_;

    // The speed falls from 1.0 to 0.0 over the ramp.  The last frame of the
    // ramp reports 0.0, so the deck stops exactly at the end of the ramp.
    const float speed = 1.0f - static_cast<float>(done + 1) / static_cast<float>(total);

    // The signal fades out at the end of the ramp: the pause that follows
    // the brake is then silent and cannot click.
    float gain = 1.0f;
    const uint32_t remaining = total - done;
    if (brake_fade_frames_ > 0 && remaining <= brake_fade_frames_) {
        gain = static_cast<float>(remaining - 1) / static_cast<float>(brake_fade_frames_);
    }

    brake_done_frames_ = done + 1;
    if (brake_done_frames_ >= total) {
        // The ramp is over: the deck pauses and the ramp is reset, so the
        // next playback starts at the normal speed again.
        brake_running_ = false;
        brake_finished_ = true;
        brake_total_frames_ = 0;
        brake_fade_frames_ = 0;
        brake_done_frames_ = 0;
    }

    return RampStep{std::max(0.0f, speed), std::max(0.0f, gain)};
}

} // namespace phairdj
