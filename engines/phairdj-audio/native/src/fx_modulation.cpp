// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * fx_modulation.cpp — The modulated DJ effects: stereo flanger and phaser.
 *
 * Realtime safety: `process()` allocates nothing, takes no lock and calls
 * no system function.  The delay lines of the flanger are sized in its
 * constructor; the phaser needs no buffer at all.
 */

#include "fx_modulation.hpp"

#include "dsp.hpp"

#include <algorithm>
#include <cmath>

namespace phairdj {

namespace {

/** Clamp a float into a range; a value that is not finite becomes the low end. */
float clamp_finite(float value, float low, float high) noexcept {
    if (!std::isfinite(value)) return low;
    return std::clamp(value, low, high);
}

/** Wrap a phase in cycles into the range [0.0, 1.0). */
double wrap_phase(double phase) noexcept {
    if (phase >= 1.0) return phase - std::floor(phase);
    if (phase < 0.0) return phase - std::floor(phase);
    return phase;
}

} // namespace

// ---------------------------------------------------------------------------
// Flanger
// ---------------------------------------------------------------------------

Flanger::Flanger() {
    // The delay lines are sized once and never grow again: the longest delay
    // the flanger accepts has to fit into them at every supported rate.
    line_left_.allocate(defaults::FX_FLANGER_MAX_FRAMES);
    line_right_.allocate(defaults::FX_FLANGER_MAX_FRAMES);

    configure(44100.0, defaults::SMOOTHING_MS);
}

void Flanger::configure(double sample_rate, double smoothing_ms) noexcept {
    const double rate = (sample_rate > 0.0) ? sample_rate : 44100.0;
    sample_rate_.store(rate, std::memory_order_relaxed);
    set_smoothing_ms(smoothing_ms);
}

void Flanger::set_smoothing_ms(double smoothing_ms) noexcept {
    const double clamped_ms = std::clamp(smoothing_ms,
                                         defaults::SMOOTHING_MIN_MS,
                                         defaults::SMOOTHING_MAX_MS);
    smoothing_coef_.store(
        static_cast<float>(smoothing_coefficient(clamped_ms / 1000.0,
                                                 sample_rate_.load(std::memory_order_relaxed))),
        std::memory_order_relaxed);
}

void Flanger::set_wet(float wet) noexcept {
    wet_target_.store(clamp_finite(wet, defaults::FX_WET_MIN, defaults::FX_WET_MAX),
                      std::memory_order_relaxed);
}

void Flanger::set_rate_hz(float rate_hz) noexcept {
    rate_target_.store(clamp_finite(rate_hz,
                                    defaults::FX_MODULATION_RATE_MIN_HZ,
                                    defaults::FX_MODULATION_RATE_MAX_HZ),
                       std::memory_order_relaxed);
}

void Flanger::set_depth(float depth) noexcept {
    depth_target_.store(clamp_finite(depth,
                                     defaults::FX_MODULATION_DEPTH_MIN,
                                     defaults::FX_MODULATION_DEPTH_MAX),
                        std::memory_order_relaxed);
}

void Flanger::set_feedback(float feedback) noexcept {
    feedback_target_.store(clamp_finite(feedback,
                                        defaults::FX_FLANGER_FEEDBACK_MIN,
                                        defaults::FX_FLANGER_FEEDBACK_MAX),
                           std::memory_order_relaxed);
}

float Flanger::wet() const noexcept {
    return wet_target_.load(std::memory_order_relaxed);
}

float Flanger::rate_hz() const noexcept {
    return rate_target_.load(std::memory_order_relaxed);
}

float Flanger::depth() const noexcept {
    return depth_target_.load(std::memory_order_relaxed);
}

float Flanger::feedback() const noexcept {
    return feedback_target_.load(std::memory_order_relaxed);
}

void Flanger::process(float* interleaved, uint32_t frames) noexcept {
    if (interleaved == nullptr || frames == 0) return;

    const float target_wet = wet_target_.load(std::memory_order_relaxed);
    const float target_rate = rate_target_.load(std::memory_order_relaxed);
    const float target_depth = depth_target_.load(std::memory_order_relaxed);
    const float target_feedback = feedback_target_.load(std::memory_order_relaxed);

    const float coef = smoothing_coef_.load(std::memory_order_relaxed);
    const double rate = sample_rate_.load(std::memory_order_relaxed);

    // The line has to hold the longest delay the flanger accepts, so the
    // upper limit of the delay is its capacity.
    const std::size_t capacity = line_left_.capacity();
    const float max_delay_frames =
        static_cast<float>(capacity > 2 ? capacity - 2 : 1);
    const float min_delay_frames =
        std::max(1.0f, static_cast<float>(defaults::FX_FLANGER_MIN_DELAY_MS * 0.001 * rate));

    for (uint32_t i = 0; i < frames; ++i) {
        // Every continuous parameter is ramped, so no change clicks.
        smoothed_wet_ = smooth_step(smoothed_wet_, target_wet, coef);
        smoothed_rate_hz_ = smooth_step(smoothed_rate_hz_, target_rate, coef);
        smoothed_depth_ = smooth_step(smoothed_depth_, target_depth, coef);
        smoothed_feedback_ = smooth_step(smoothed_feedback_, target_feedback, coef);

        // The LFO runs in cycles; the right channel is a quarter of a cycle
        // behind the left one, so the stereo image moves.
        const double phase_step = static_cast<double>(smoothed_rate_hz_) / rate;
        phase_left_ = wrap_phase(phase_left_ + phase_step);
        phase_right_ = wrap_phase(phase_left_ + defaults::FX_STEREO_LFO_OFFSET_CYCLES);

        const double modulation_left = std::sin(2.0 * M_PI * phase_left_);
        const double modulation_right = std::sin(2.0 * M_PI * phase_right_);

        const double sweep = static_cast<double>(smoothed_depth_) *
                             defaults::FX_FLANGER_MAX_SWEEP_MS;
        const double delay_ms_left = defaults::FX_FLANGER_BASE_DELAY_MS +
                                     sweep * modulation_left;
        const double delay_ms_right = defaults::FX_FLANGER_BASE_DELAY_MS +
                                      sweep * modulation_right;

        const float delay_frames_left = std::clamp(
            static_cast<float>(delay_ms_left * 0.001 * rate),
            min_delay_frames, max_delay_frames);
        const float delay_frames_right = std::clamp(
            static_cast<float>(delay_ms_right * 0.001 * rate),
            min_delay_frames, max_delay_frames);

        float left  = interleaved[i * 2];
        float right = interleaved[i * 2 + 1];

        const float delayed_left  = line_left_.read(write_position_, delay_frames_left);
        const float delayed_right = line_right_.read(write_position_, delay_frames_right);

        // The feedback path writes the delayed signal back into the line.
        line_left_.write(write_position_, left + delayed_left * smoothed_feedback_);
        line_right_.write(write_position_, right + delayed_right * smoothed_feedback_);
        write_position_++;

        // The wet share scales the effect; the dry signal always stays.
        left  += delayed_left * smoothed_wet_;
        right += delayed_right * smoothed_wet_;

        interleaved[i * 2]     = left;
        interleaved[i * 2 + 1] = right;
    }
}

// ---------------------------------------------------------------------------
// Phaser
// ---------------------------------------------------------------------------

Phaser::Phaser() {
    configure(44100.0, defaults::SMOOTHING_MS);
}

void Phaser::configure(double sample_rate, double smoothing_ms) noexcept {
    const double rate = (sample_rate > 0.0) ? sample_rate : 44100.0;
    sample_rate_.store(rate, std::memory_order_relaxed);
    set_smoothing_ms(smoothing_ms);
}

void Phaser::set_smoothing_ms(double smoothing_ms) noexcept {
    const double clamped_ms = std::clamp(smoothing_ms,
                                         defaults::SMOOTHING_MIN_MS,
                                         defaults::SMOOTHING_MAX_MS);
    smoothing_coef_.store(
        static_cast<float>(smoothing_coefficient(clamped_ms / 1000.0,
                                                 sample_rate_.load(std::memory_order_relaxed))),
        std::memory_order_relaxed);
}

void Phaser::set_wet(float wet) noexcept {
    wet_target_.store(clamp_finite(wet, defaults::FX_WET_MIN, defaults::FX_WET_MAX),
                      std::memory_order_relaxed);
}

void Phaser::set_rate_hz(float rate_hz) noexcept {
    rate_target_.store(clamp_finite(rate_hz,
                                    defaults::FX_MODULATION_RATE_MIN_HZ,
                                    defaults::FX_MODULATION_RATE_MAX_HZ),
                       std::memory_order_relaxed);
}

void Phaser::set_depth(float depth) noexcept {
    depth_target_.store(clamp_finite(depth,
                                     defaults::FX_MODULATION_DEPTH_MIN,
                                     defaults::FX_MODULATION_DEPTH_MAX),
                        std::memory_order_relaxed);
}

void Phaser::set_feedback(float feedback) noexcept {
    feedback_target_.store(clamp_finite(feedback,
                                        defaults::FX_PHASER_FEEDBACK_MIN,
                                        defaults::FX_PHASER_FEEDBACK_MAX),
                           std::memory_order_relaxed);
}

float Phaser::wet() const noexcept {
    return wet_target_.load(std::memory_order_relaxed);
}

float Phaser::rate_hz() const noexcept {
    return rate_target_.load(std::memory_order_relaxed);
}

float Phaser::depth() const noexcept {
    return depth_target_.load(std::memory_order_relaxed);
}

float Phaser::feedback() const noexcept {
    return feedback_target_.load(std::memory_order_relaxed);
}

bool Phaser::active() const noexcept {
    return smoothed_wet_ >= defaults::FX_WET_EPSILON ||
           wet_target_.load(std::memory_order_relaxed) > defaults::FX_WET_EPSILON;
}

void Phaser::set_frequency(AllPassStage* stages, double frequency_hz) noexcept {
    // The stages of a cascade are spread around the corner frequency, so the
    // notches of the cascade do not fall on top of each other.
    for (int stage = 0; stage < kStageCount; ++stage) {
        const double offset = defaults::FX_PHASER_STAGE_OFFSETS[stage];
        const double frequency = std::clamp(frequency_hz * offset,
                                            defaults::FX_PHASER_MIN_HZ,
                                            defaults::FX_PHASER_MAX_HZ);

        // The pole of a Schroeder all-pass filter: the smaller the corner
        // frequency, the closer the pole sits at the unit circle.
        const double tangent = std::tan(M_PI * frequency / sample_rate_.load(std::memory_order_relaxed));
        const double pole = std::clamp((1.0 - tangent) / (1.0 + tangent), 0.0, 0.999);
        stages[stage].target_coefficient_ = static_cast<float>(pole);
    }
}

float Phaser::run_cascade(AllPassStage* stages, float input) noexcept {
    float value = input;
    for (int stage = 0; stage < kStageCount; ++stage) {
        AllPassStage& current = stages[stage];

        // The coefficient is ramped towards its target, so the sweep of the
        // corner frequency does not produce a zipper noise.
        current.coefficient_ +=
            (current.target_coefficient_ - current.coefficient_) *
            (1.0f / static_cast<float>(kCoefficientUpdateFrames));

        const float delayed = current.input_;
        const float output = current.coefficient_ * value + delayed -
                             current.coefficient_ * current.output_;
        current.input_ = value;
        current.output_ = output;
        value = output;
    }
    return value;
}

void Phaser::process(float* interleaved, uint32_t frames) noexcept {
    if (interleaved == nullptr || frames == 0) return;

    const float target_wet = wet_target_.load(std::memory_order_relaxed);
    const float target_rate = rate_target_.load(std::memory_order_relaxed);
    const float target_depth = depth_target_.load(std::memory_order_relaxed);
    const float target_feedback = feedback_target_.load(std::memory_order_relaxed);

    const float coef = smoothing_coef_.load(std::memory_order_relaxed);
    const double rate = sample_rate_.load(std::memory_order_relaxed);

    for (uint32_t i = 0; i < frames; ++i) {
        smoothed_wet_ = smooth_step(smoothed_wet_, target_wet, coef);
        smoothed_rate_hz_ = smooth_step(smoothed_rate_hz_, target_rate, coef);
        smoothed_depth_ = smooth_step(smoothed_depth_, target_depth, coef);
        smoothed_feedback_ = smooth_step(smoothed_feedback_, target_feedback, coef);

        const double phase_step = static_cast<double>(smoothed_rate_hz_) / rate;
        phase_left_ = wrap_phase(phase_left_ + phase_step);
        phase_right_ = wrap_phase(phase_left_ + defaults::FX_STEREO_LFO_OFFSET_CYCLES);

        const double modulation_left = std::sin(2.0 * M_PI * phase_left_);
        const double modulation_right = std::sin(2.0 * M_PI * phase_right_);

        // The corner frequency follows the LFO over a range of octaves.
        const double range = static_cast<double>(smoothed_depth_) *
                             defaults::FX_PHASER_SWEEP_OCTAVES;
        const double frequency_left = defaults::FX_PHASER_CENTER_HZ *
                                      std::pow(2.0, range * modulation_left);
        const double frequency_right = defaults::FX_PHASER_CENTER_HZ *
                                       std::pow(2.0, range * modulation_right);

        // The corner frequency is updated every few frames; between the
        // updates the poles of the stages are ramped towards their target.
        if (frames_until_update_ == 0) {
            set_frequency(stages_left_, frequency_left);
            set_frequency(stages_right_, frequency_right);
            frames_until_update_ = kCoefficientUpdateFrames;
        }
        frames_until_update_--;

        float left  = interleaved[i * 2];
        float right = interleaved[i * 2 + 1];

        if (active()) {
            // The feedback path feeds the output of the cascade back into
            // its input; it is what makes the notches of the phaser ring.
            const float input_left  = left + feedback_left_ * smoothed_feedback_;
            const float input_right = right + feedback_right_ * smoothed_feedback_;

            const float wet_left  = run_cascade(stages_left_, input_left);
            const float wet_right = run_cascade(stages_right_, input_right);

            feedback_left_ = wet_left;
            feedback_right_ = wet_right;

            left  += wet_left * smoothed_wet_;
            right += wet_right * smoothed_wet_;
        } else {
            // Fast path: the cascade is not run while the effect is silent.
            feedback_left_ = 0.0f;
            feedback_right_ = 0.0f;
        }

        interleaved[i * 2]     = left;
        interleaved[i * 2 + 1] = right;
    }
}

} // namespace phairdj
