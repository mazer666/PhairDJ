// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * fx_modulation.hpp — The modulated DJ effects: stereo flanger and phaser.
 *
 * Both effects are modulation effects: an LFO moves a parameter of the
 * effect, and the movement is what the DJ hears.
 *
 *   - the flanger reads a short delay line whose delay time is swept by the
 *     LFO; the feedback path repeats the swept signal,
 *   - the phaser runs a signal through a cascade of four all-pass filters
 *     whose corner frequency is swept by the LFO; the feedback path feeds
 *     the output of the cascade back into its input.
 *
 * Realtime rules (AGENTS.md):
 *   - every buffer is allocated before the audio callback runs: the delay
 *     lines of the flanger in the constructor;
 *   - `process()` never allocates, never locks and never calls the system;
 *   - every continuous parameter is smoothed, so no change clicks.
 */

#pragma once

#include "engine_defaults.hpp"
#include "fx_delay_line.hpp"

#include <atomic>
#include <cstdint>

namespace phairdj {

/**
 * Stereo flanger: a short delay line whose delay time is swept by an LFO.
 *
 * The sweep of the two channels is offset by a quarter of a cycle, so the
 * stereo image of the effect moves instead of standing still.
 *
 * The wet share is a crossfade between the dry signal and the delayed
 * signal: a wet share of 0.0 leaves the signal untouched, a wet share of
 * 1.0 leaves only the delayed signal.
 */
class Flanger {
public:
    /** Create the flanger and size its delay lines. */
    Flanger();

    /**
     * Prepare the effect for a stream.
     *
     * @param sample_rate   Output sample rate in Hz.
     * @param smoothing_ms  Ramp time of every continuous parameter.
     */
    void configure(double sample_rate, double smoothing_ms) noexcept;

    /** Change the ramp time of every continuous parameter. */
    void set_smoothing_ms(double smoothing_ms) noexcept;

    // ------------------------------------------------------------------
    // Control API  (control thread; realtime-safe)
    // ------------------------------------------------------------------

    /** Set the wet share of the flanger (0.0 … 1.0). */
    void set_wet(float wet) noexcept;

    /** Set the rate of the LFO in Hz (0.05 … 8.0). */
    void set_rate_hz(float rate_hz) noexcept;

    /** Set the depth of the modulation (0.0 … 1.0). */
    void set_depth(float depth) noexcept;

    /** Set the feedback of the delay line (0.0 … 0.9). */
    void set_feedback(float feedback) noexcept;

    // ------------------------------------------------------------------
    // Queries  (control thread)
    // ------------------------------------------------------------------

    /** Wet share of the flanger. */
    float wet() const noexcept;

    /** Rate of the LFO in Hz. */
    float rate_hz() const noexcept;

    /** Depth of the modulation. */
    float depth() const noexcept;

    /** Feedback of the delay line. */
    float feedback() const noexcept;

    // ------------------------------------------------------------------
    // Audio callback API
    // ------------------------------------------------------------------

    /**
     * Process `frames` interleaved stereo frames in place.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void process(float* interleaved, uint32_t frames) noexcept;

private:
    // --- delay lines, allocated in the constructor ----------------------
    DelayLine line_left_;
    DelayLine line_right_;
    uint64_t write_position_{0};

    // --- the two LFO phases, one per channel ----------------------------
    double phase_left_{0.0};
    double phase_right_{0.0};

    // --- targets, written by the control thread -------------------------
    std::atomic<float> wet_target_{defaults::FX_FLANGER_WET_DEFAULT};
    std::atomic<float> rate_target_{defaults::FX_MODULATION_RATE_DEFAULT_HZ};
    std::atomic<float> depth_target_{defaults::FX_MODULATION_DEPTH_DEFAULT};
    std::atomic<float> feedback_target_{defaults::FX_FLANGER_FEEDBACK_DEFAULT};

    // --- realtime state, only touched by the audio callback ------------
    std::atomic<double> sample_rate_{44100.0};
    std::atomic<float>  smoothing_coef_{0.002f};

    float smoothed_wet_{defaults::FX_FLANGER_WET_DEFAULT};
    float smoothed_rate_hz_{defaults::FX_MODULATION_RATE_DEFAULT_HZ};
    float smoothed_depth_{defaults::FX_MODULATION_DEPTH_DEFAULT};
    float smoothed_feedback_{defaults::FX_FLANGER_FEEDBACK_DEFAULT};
};

/**
 * Stereo phaser: a cascade of four all-pass filters per channel.
 *
 * The corner frequency of the all-pass filters is swept by an LFO; the two
 * channels are swept with a quarter of a cycle between them, so the notches
 * of the stereo image move.
 *
 * The wet share is a crossfade between the dry signal and the signal of the
 * cascade: a wet share of 0.0 leaves the signal untouched.
 */
class Phaser {
public:
    /** Create the phaser and clear its filters. */
    Phaser();

    /**
     * Prepare the effect for a stream.
     *
     * @param sample_rate   Output sample rate in Hz.
     * @param smoothing_ms  Ramp time of every continuous parameter.
     */
    void configure(double sample_rate, double smoothing_ms) noexcept;

    /** Change the ramp time of every continuous parameter. */
    void set_smoothing_ms(double smoothing_ms) noexcept;

    // ------------------------------------------------------------------
    // Control API  (control thread; realtime-safe)
    // ------------------------------------------------------------------

    /** Set the wet share of the phaser (0.0 … 1.0). */
    void set_wet(float wet) noexcept;

    /** Set the rate of the LFO in Hz (0.05 … 8.0). */
    void set_rate_hz(float rate_hz) noexcept;

    /** Set the depth of the modulation (0.0 … 1.0). */
    void set_depth(float depth) noexcept;

    /** Set the feedback of the cascade (0.0 … 0.9). */
    void set_feedback(float feedback) noexcept;

    // ------------------------------------------------------------------
    // Queries  (control thread)
    // ------------------------------------------------------------------

    /** Wet share of the phaser. */
    float wet() const noexcept;

    /** Rate of the LFO in Hz. */
    float rate_hz() const noexcept;

    /** Depth of the modulation. */
    float depth() const noexcept;

    /** Feedback of the cascade. */
    float feedback() const noexcept;

    // ------------------------------------------------------------------
    // Audio callback API
    // ------------------------------------------------------------------

    /**
     * Process `frames` interleaved stereo frames in place.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void process(float* interleaved, uint32_t frames) noexcept;

private:
    /** Number of all-pass filters per channel of the cascade. */
    static constexpr int kStageCount = 4;

    /** Frames between two updates of the corner frequency of the filters. */
    static constexpr uint32_t kCoefficientUpdateFrames = 32;

    /** One all-pass filter of the cascade. */
    struct AllPassStage {
        float input_{0.0f};   /**< The previous input of the stage. */
        float output_{0.0f};  /**< The previous output of the stage. */
        float coefficient_{0.0f};  /**< The pole of the stage (0.0 … 1.0). */
        float target_coefficient_{0.0f};  /**< The pole the stage moves to. */
    };

    /** True while the wet share is high enough to run the cascade. */
    bool active() const noexcept;

    /** Set the corner frequency of every stage of a channel. */
    void set_frequency(AllPassStage* stages, double frequency_hz) noexcept;

    /** Run the cascade of one channel and return its output. */
    float run_cascade(AllPassStage* stages, float input) noexcept;

    // --- the two LFO phases, one per channel ----------------------------
    double phase_left_{0.0};
    double phase_right_{0.0};

    // --- targets, written by the control thread -------------------------
    std::atomic<float> wet_target_{defaults::FX_PHASER_WET_DEFAULT};
    std::atomic<float> rate_target_{defaults::FX_MODULATION_RATE_DEFAULT_HZ};
    std::atomic<float> depth_target_{defaults::FX_MODULATION_DEPTH_DEFAULT};
    std::atomic<float> feedback_target_{defaults::FX_PHASER_FEEDBACK_DEFAULT};

    // --- realtime state, only touched by the audio callback ------------
    std::atomic<double> sample_rate_{44100.0};
    std::atomic<float>  smoothing_coef_{0.002f};

    float smoothed_wet_{defaults::FX_PHASER_WET_DEFAULT};
    float smoothed_rate_hz_{defaults::FX_MODULATION_RATE_DEFAULT_HZ};
    float smoothed_depth_{defaults::FX_MODULATION_DEPTH_DEFAULT};
    float smoothed_feedback_{defaults::FX_PHASER_FEEDBACK_DEFAULT};

    AllPassStage stages_left_[kStageCount];
    AllPassStage stages_right_[kStageCount];

    /** The output of the cascade of the previous frame, per channel. */
    float feedback_left_{0.0f};
    float feedback_right_{0.0f};

    /** Frames until the next update of the corner frequency. */
    uint32_t frames_until_update_{0};
};

} // namespace phairdj
