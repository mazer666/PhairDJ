// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * fx.cpp — Per-deck DJ effects: stereo echo/delay and Schroeder reverb.
 *
 * The effect chain of a deck runs behind the equaliser and the channel
 * filter and in front of the channel fader, so the pre-fader cue tap and the
 * master output both carry the effects.
 *
 * Realtime safety: `process()` allocates nothing, takes no lock and calls no
 * system function.  Every buffer is sized before the audio callback runs.
 */

#include "fx.hpp"

#include <algorithm>
#include <cmath>
#include <new>

namespace phairdj {

namespace {

/** Clamp a float into a range; a value that is not finite becomes the low end. */
float clamp_finite(float value, float low, float high) noexcept {
    if (!std::isfinite(value)) return low;
    return std::clamp(value, low, high);
}

/** Clamp a double into a range; a value that is not finite becomes the low end. */
double clamp_finite(double value, double low, double high) noexcept {
    if (!std::isfinite(value)) return low;
    return std::clamp(value, low, high);
}

} // namespace

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

DeckFx::DeckFx() {
    // The delay lines are sized once and never grow again: the longest delay
    // the engine accepts has to fit into them at every supported rate.
    echo_line_left_.allocate(defaults::FX_ECHO_MAX_FRAMES);
    echo_line_right_.allocate(defaults::FX_ECHO_MAX_FRAMES);

    configure(44100.0, defaults::SMOOTHING_MS);
}

void DeckFx::configure(double sample_rate, double smoothing_ms) noexcept {
    const double rate = (sample_rate > 0.0) ? sample_rate : 44100.0;
    sample_rate_.store(rate, std::memory_order_relaxed);

    const double clamped_ms = std::clamp(smoothing_ms,
                                         defaults::SMOOTHING_MIN_MS,
                                         defaults::SMOOTHING_MAX_MS);
    smoothing_coef_.store(
        static_cast<float>(smoothing_coefficient(clamped_ms / 1000.0, rate)),
        std::memory_order_relaxed);

    // The modulated effects follow the sample rate as well.
    flanger_.configure(rate, clamped_ms);
    phaser_.configure(rate, clamped_ms);

    // The reverb lines follow the sample rate, so they are sized here.  The
    // method allocates and therefore belongs to the control thread.
    try {
        reverb_left_.configure(rate, 0);
        reverb_right_.configure(rate, 1);
    } catch (const std::bad_alloc&) {
        // The network keeps the lines it had; the effects stay usable, only
        // the room of the reverb does not follow the new rate.
    }
}

void DeckFx::set_smoothing_ms(double smoothing_ms) noexcept {
    const double clamped_ms = std::clamp(smoothing_ms,
                                         defaults::SMOOTHING_MIN_MS,
                                         defaults::SMOOTHING_MAX_MS);
    smoothing_coef_.store(
        static_cast<float>(smoothing_coefficient(
            clamped_ms / 1000.0, sample_rate_.load(std::memory_order_relaxed))),
        std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Control API
// ---------------------------------------------------------------------------

void DeckFx::set_echo_wet(float wet) noexcept {
    echo_wet_target_.store(clamp_finite(wet, defaults::FX_WET_MIN, defaults::FX_WET_MAX),
                           std::memory_order_relaxed);
}

void DeckFx::set_echo_feedback(float feedback) noexcept {
    echo_feedback_target_.store(
        clamp_finite(feedback, defaults::FX_ECHO_FEEDBACK_MIN, defaults::FX_ECHO_FEEDBACK_MAX),
        std::memory_order_relaxed);
}

void DeckFx::set_echo_delay_ms(float delay_ms) noexcept {
    echo_delay_target_ms_.store(
        clamp_finite(static_cast<double>(delay_ms),
                     defaults::FX_ECHO_DELAY_MIN_MS,
                     defaults::FX_ECHO_DELAY_MAX_MS),
        std::memory_order_relaxed);
}

void DeckFx::set_reverb_wet(float wet) noexcept {
    reverb_wet_target_.store(clamp_finite(wet, defaults::FX_WET_MIN, defaults::FX_WET_MAX),
                             std::memory_order_relaxed);
}

void DeckFx::set_reverb_decay(float decay) noexcept {
    reverb_decay_target_.store(
        clamp_finite(decay, defaults::FX_REVERB_DECAY_MIN, defaults::FX_REVERB_DECAY_MAX),
        std::memory_order_relaxed);
}

void DeckFx::set_flanger_wet(float wet) noexcept {
    flanger_.set_wet(wet);
}

void DeckFx::set_flanger_rate_hz(float rate_hz) noexcept {
    flanger_.set_rate_hz(rate_hz);
}

void DeckFx::set_flanger_depth(float depth) noexcept {
    flanger_.set_depth(depth);
}

void DeckFx::set_flanger_feedback(float feedback) noexcept {
    flanger_.set_feedback(feedback);
}

void DeckFx::set_phaser_wet(float wet) noexcept {
    phaser_.set_wet(wet);
}

void DeckFx::set_phaser_rate_hz(float rate_hz) noexcept {
    phaser_.set_rate_hz(rate_hz);
}

void DeckFx::set_phaser_depth(float depth) noexcept {
    phaser_.set_depth(depth);
}

void DeckFx::set_phaser_feedback(float feedback) noexcept {
    phaser_.set_feedback(feedback);
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

float DeckFx::echo_wet() const noexcept {
    return echo_wet_target_.load(std::memory_order_relaxed);
}

float DeckFx::echo_feedback() const noexcept {
    return echo_feedback_target_.load(std::memory_order_relaxed);
}

float DeckFx::echo_delay_ms() const noexcept {
    return static_cast<float>(echo_delay_target_ms_.load(std::memory_order_relaxed));
}

float DeckFx::reverb_wet() const noexcept {
    return reverb_wet_target_.load(std::memory_order_relaxed);
}

float DeckFx::reverb_decay() const noexcept {
    return reverb_decay_target_.load(std::memory_order_relaxed);
}

float DeckFx::flanger_wet() const noexcept {
    return flanger_.wet();
}

float DeckFx::flanger_rate_hz() const noexcept {
    return flanger_.rate_hz();
}

float DeckFx::flanger_depth() const noexcept {
    return flanger_.depth();
}

float DeckFx::flanger_feedback() const noexcept {
    return flanger_.feedback();
}

float DeckFx::phaser_wet() const noexcept {
    return phaser_.wet();
}

float DeckFx::phaser_rate_hz() const noexcept {
    return phaser_.rate_hz();
}

float DeckFx::phaser_depth() const noexcept {
    return phaser_.depth();
}

float DeckFx::phaser_feedback() const noexcept {
    return phaser_.feedback();
}

bool DeckFx::is_bypassed() const noexcept {
    return smoothed_echo_wet_ < defaults::FX_WET_EPSILON &&
           smoothed_reverb_wet_ < defaults::FX_WET_EPSILON &&
           echo_wet_target_.load(std::memory_order_relaxed) < defaults::FX_WET_EPSILON &&
           reverb_wet_target_.load(std::memory_order_relaxed) < defaults::FX_WET_EPSILON &&
           flanger_.wet() < defaults::FX_WET_EPSILON &&
           phaser_.wet() < defaults::FX_WET_EPSILON;
}

// ---------------------------------------------------------------------------
// Audio callback
// ---------------------------------------------------------------------------

bool DeckFx::echo_active() const noexcept {
    return smoothed_echo_wet_ >= defaults::FX_WET_EPSILON ||
           echo_wet_target_.load(std::memory_order_relaxed) > defaults::FX_WET_EPSILON;
}

bool DeckFx::reverb_active() const noexcept {
    return smoothed_reverb_wet_ >= defaults::FX_WET_EPSILON ||
           reverb_wet_target_.load(std::memory_order_relaxed) > defaults::FX_WET_EPSILON;
}

void DeckFx::process(float* interleaved, uint32_t frames) noexcept {
    if (interleaved == nullptr || frames == 0) return;

    // The modulated effects run before the echo and the reverb, so the tail
    // of the reverb carries the modulated signal as well.
    flanger_.process(interleaved, frames);
    phaser_.process(interleaved, frames);

    const float target_echo_wet = echo_wet_target_.load(std::memory_order_relaxed);
    const float target_echo_feedback = echo_feedback_target_.load(std::memory_order_relaxed);
    const double target_echo_delay = echo_delay_target_ms_.load(std::memory_order_relaxed);
    const float target_reverb_wet = reverb_wet_target_.load(std::memory_order_relaxed);
    const float target_reverb_decay = reverb_decay_target_.load(std::memory_order_relaxed);

    const float coef = smoothing_coef_.load(std::memory_order_relaxed);
    const double rate = sample_rate_.load(std::memory_order_relaxed);

    // The delay of the echo in frames.  The line has to hold the longest
    // delay the engine accepts, so the upper limit is its capacity.
    const std::size_t capacity = echo_line_left_.capacity();
    const float max_delay_frames =
        static_cast<float>(capacity > 2 ? capacity - 2 : 1);
    const float min_delay_frames =
        static_cast<float>(defaults::FX_ECHO_DELAY_MIN_MS * 0.001 * rate);

    // The reverb is only fed while it contributes to the output.  When the
    // effect is armed again its state is cleared, so an old tail never blooms
    // back into the output.
    if (reverb_active() && !reverb_armed_) {
        reverb_left_.clear();
        reverb_right_.clear();
        reverb_armed_ = true;
    } else if (!reverb_active() && reverb_armed_) {
        reverb_armed_ = false;
    }

    for (uint32_t i = 0; i < frames; ++i) {
        // Every continuous parameter is ramped, so no change clicks.
        smoothed_echo_wet_ =
            smooth_step(smoothed_echo_wet_, target_echo_wet, coef);
        smoothed_echo_feedback_ =
            smooth_step(smoothed_echo_feedback_, target_echo_feedback, coef);
        smoothed_echo_delay_ms_ +=
            (target_echo_delay - smoothed_echo_delay_ms_) * static_cast<double>(coef);
        smoothed_reverb_wet_ =
            smooth_step(smoothed_reverb_wet_, target_reverb_wet, coef);
        smoothed_reverb_decay_ =
            smooth_step(smoothed_reverb_decay_, target_reverb_decay, coef);

        float left  = interleaved[i * 2];
        float right = interleaved[i * 2 + 1];

        // --- stereo echo ------------------------------------------------
        if (smoothed_echo_wet_ >= defaults::FX_WET_EPSILON) {
            const float delay_frames = std::clamp(
                static_cast<float>(smoothed_echo_delay_ms_ * 0.001 * rate),
                min_delay_frames, max_delay_frames);

            const float echo_left  = echo_line_left_.read(write_position_, delay_frames);
            const float echo_right = echo_line_right_.read(write_position_, delay_frames);

            // The feedback path writes the echoed signal back into the line.
            echo_line_left_.write(write_position_,
                                  left + echo_left * smoothed_echo_feedback_);
            echo_line_right_.write(write_position_,
                                   right + echo_right * smoothed_echo_feedback_);

            left  += echo_left * smoothed_echo_wet_;
            right += echo_right * smoothed_echo_wet_;
        } else {
            // Fast path: the lines still follow the dry signal, so the echo
            // is primed and the effect never replays a stale tail.
            echo_line_left_.write(write_position_, left);
            echo_line_right_.write(write_position_, right);
        }
        write_position_++;

        // --- stereo reverb -----------------------------------------------
        if (smoothed_reverb_wet_ >= defaults::FX_WET_EPSILON) {
            reverb_left_.set_feedback(smoothed_reverb_decay_);
            reverb_right_.set_feedback(smoothed_reverb_decay_);

            const float wet_left  = reverb_left_.process(left);
            const float wet_right = reverb_right_.process(right);

            left  += wet_left * smoothed_reverb_wet_;
            right += wet_right * smoothed_reverb_wet_;
        }

        interleaved[i * 2]     = left;
        interleaved[i * 2 + 1] = right;
    }
}

} // namespace phairdj
