// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * fx_modulation_test.cpp — Tests for the modulated DJ effects.
 *
 * Covered behaviour:
 *   - the flanger produces a modulated wet signal that differs from the dry
 *     signal and from the signal of a static flanger
 *   - the phaser produces a modulated wet signal that differs from the dry
 *     signal and from the signal of a static phaser
 *   - a wet mix of 0.0 leaves the signal untouched (bypass)
 *   - the arguments of every setter are clamped into the accepted range
 *   - the output stays finite under the strongest settings
 */

#include "fx.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <limits>
#include <vector>

namespace {

constexpr double kSampleRate = 44100.0;

/** Frames of the test signals. */
constexpr uint32_t kTestFrames = 16384;

/** Length of the click that is fed into the effects. */
constexpr uint32_t kBurstFrames = 8;

/** A signal of silence with a short click at the beginning. */
std::vector<float> impulse_signal(uint32_t frames, float amplitude = 1.0f) {
    std::vector<float> signal(frames * 2, 0.0f);
    for (uint32_t frame = 0; frame < kBurstFrames && frame < frames; ++frame) {
        signal[frame * 2]     = amplitude;
        signal[frame * 2 + 1] = amplitude;
    }
    return signal;
}

/** A signal of a sine of 440 Hz, the test tone of the suite. */
std::vector<float> tone_signal(uint32_t frames) {
    std::vector<float> signal(frames * 2, 0.0f);
    for (uint32_t frame = 0; frame < frames; ++frame) {
        const float value =
            0.5f * std::sin(2.0f * static_cast<float>(M_PI) * 440.0f *
                            static_cast<float>(frame) / 44100.0f);
        signal[frame * 2]     = value;
        signal[frame * 2 + 1] = value;
    }
    return signal;
}

/** Largest absolute sample of a signal. */
float peak_of(const std::vector<float>& signal) {
    float peak = 0.0f;
    for (const float sample : signal) peak = std::max(peak, std::fabs(sample));
    return peak;
}

/** The mean of the absolute difference of two signals of equal length. */
float mean_difference(const std::vector<float>& first, const std::vector<float>& second) {
    if (first.size() != second.size() || first.empty()) return 0.0f;
    double sum = 0.0;
    for (std::size_t i = 0; i < first.size(); ++i) {
        sum += std::fabs(static_cast<double>(first[i]) - static_cast<double>(second[i]));
    }
    return static_cast<float>(sum / static_cast<double>(first.size()));
}

/** Let the effect settle, so the ramps have reached their targets. */
void warm_up(phairdj::DeckFx& fx) {
    std::vector<float> silence(kTestFrames * 2, 0.0f);
    fx.process(silence.data(), kTestFrames);
}

} // namespace

// ---------------------------------------------------------------------------
// Flanger
// ---------------------------------------------------------------------------

TEST(FxFlanger, TheModulationChangesTheSignal) {
    phairdj::DeckFx static_flanger;
    phairdj::DeckFx modulated_flanger;
    static_flanger.configure(kSampleRate, 10.0);
    modulated_flanger.configure(kSampleRate, 10.0);

    static_flanger.set_flanger_wet(1.0f);
    static_flanger.set_flanger_depth(0.0f);
    static_flanger.set_flanger_feedback(0.0f);

    modulated_flanger.set_flanger_wet(1.0f);
    modulated_flanger.set_flanger_rate_hz(4.0f);
    modulated_flanger.set_flanger_depth(1.0f);
    modulated_flanger.set_flanger_feedback(0.5f);

    warm_up(static_flanger);
    warm_up(modulated_flanger);

    std::vector<float> dry = tone_signal(kTestFrames);
    std::vector<float> static_signal = dry;
    std::vector<float> modulated_signal = dry;

    static_flanger.process(static_signal.data(), kTestFrames);
    modulated_flanger.process(modulated_signal.data(), kTestFrames);

    // The modulated flanger differs from the dry signal and from the static
    // flanger, so the LFO really moves the delay time.
    EXPECT_GT(mean_difference(modulated_signal, dry), 1e-4f);
    EXPECT_GT(mean_difference(modulated_signal, static_signal), 1e-4f);
}

TEST(FxFlanger, TheFeedbackRepeatsTheTail) {
    phairdj::DeckFx flanger;
    flanger.configure(kSampleRate, 10.0);
    flanger.set_flanger_wet(1.0f);
    flanger.set_flanger_depth(0.0f);
    flanger.set_flanger_feedback(0.8f);
    warm_up(flanger);

    std::vector<float> signal = impulse_signal(kTestFrames);
    flanger.process(signal.data(), kTestFrames);

    // The delayed click is there and it repeats through the feedback path.
    const uint32_t delay_frames = 88;  // the base delay of 2 ms at 44.1 kHz
    EXPECT_GT(peak_of(std::vector<float>(signal.begin() + delay_frames * 2,
                                         signal.begin() + (delay_frames + 200) * 2)),
              0.2f);
    EXPECT_GT(peak_of(std::vector<float>(signal.begin() + 2 * delay_frames * 2,
                                         signal.begin() + (2 * delay_frames + 200) * 2)),
              0.02f);
}

// ---------------------------------------------------------------------------
// Phaser
// ---------------------------------------------------------------------------

TEST(FxPhaser, TheModulationChangesTheSignal) {
    phairdj::DeckFx static_phaser;
    phairdj::DeckFx modulated_phaser;
    static_phaser.configure(kSampleRate, 10.0);
    modulated_phaser.configure(kSampleRate, 10.0);

    static_phaser.set_phaser_wet(1.0f);
    static_phaser.set_phaser_depth(0.0f);
    static_phaser.set_phaser_feedback(0.0f);

    modulated_phaser.set_phaser_wet(1.0f);
    modulated_phaser.set_phaser_rate_hz(2.0f);
    modulated_phaser.set_phaser_depth(1.0f);
    modulated_phaser.set_phaser_feedback(0.5f);

    warm_up(static_phaser);
    warm_up(modulated_phaser);

    std::vector<float> dry = tone_signal(kTestFrames);
    std::vector<float> static_signal = dry;
    std::vector<float> modulated_signal = dry;

    static_phaser.process(static_signal.data(), kTestFrames);
    modulated_phaser.process(modulated_signal.data(), kTestFrames);

    EXPECT_GT(mean_difference(modulated_signal, dry), 1e-4f);
    EXPECT_GT(mean_difference(modulated_signal, static_signal), 1e-4f);
}

TEST(FxPhaser, ThePhaserIsNotTheFlanger) {
    phairdj::DeckFx flanger;
    phairdj::DeckFx phaser;
    flanger.configure(kSampleRate, 10.0);
    phaser.configure(kSampleRate, 10.0);

    flanger.set_flanger_wet(1.0f);
    flanger.set_flanger_rate_hz(3.0f);
    flanger.set_flanger_depth(1.0f);
    flanger.set_flanger_feedback(0.5f);

    phaser.set_phaser_wet(1.0f);
    phaser.set_phaser_rate_hz(3.0f);
    phaser.set_phaser_depth(1.0f);
    phaser.set_phaser_feedback(0.5f);

    warm_up(flanger);
    warm_up(phaser);

    std::vector<float> flanger_signal = tone_signal(kTestFrames);
    std::vector<float> phaser_signal = tone_signal(kTestFrames);
    flanger.process(flanger_signal.data(), kTestFrames);
    phaser.process(phaser_signal.data(), kTestFrames);

    EXPECT_GT(mean_difference(flanger_signal, phaser_signal), 1e-4f);
}

// ---------------------------------------------------------------------------
// Bypass
// ---------------------------------------------------------------------------

TEST(FxModulationBypass, AWetMixOfZeroLeavesTheSignalUntouched) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);
    fx.set_flanger_wet(0.0f);
    fx.set_flanger_rate_hz(4.0f);
    fx.set_flanger_depth(1.0f);
    fx.set_flanger_feedback(0.8f);
    fx.set_phaser_wet(0.0f);
    fx.set_phaser_rate_hz(2.0f);
    fx.set_phaser_depth(1.0f);
    fx.set_phaser_feedback(0.8f);

    std::vector<float> signal = tone_signal(kTestFrames);
    const std::vector<float> original = signal;
    fx.process(signal.data(), kTestFrames);

    for (std::size_t i = 0; i < signal.size(); ++i) {
        EXPECT_FLOAT_EQ(signal[i], original[i]);
    }
}

// ---------------------------------------------------------------------------
// Argument handling
// ---------------------------------------------------------------------------

TEST(FxModulationArguments, TheParametersAreClamped) {
    phairdj::DeckFx fx;

    fx.set_flanger_wet(2.0f);
    EXPECT_FLOAT_EQ(fx.flanger_wet(), 1.0f);
    fx.set_flanger_wet(-1.0f);
    EXPECT_FLOAT_EQ(fx.flanger_wet(), 0.0f);

    fx.set_flanger_rate_hz(100.0f);
    EXPECT_FLOAT_EQ(fx.flanger_rate_hz(), 8.0f);
    fx.set_flanger_rate_hz(0.0f);
    EXPECT_FLOAT_EQ(fx.flanger_rate_hz(), 0.05f);

    fx.set_flanger_depth(5.0f);
    EXPECT_FLOAT_EQ(fx.flanger_depth(), 1.0f);
    fx.set_flanger_depth(-1.0f);
    EXPECT_FLOAT_EQ(fx.flanger_depth(), 0.0f);

    fx.set_flanger_feedback(1.5f);
    EXPECT_FLOAT_EQ(fx.flanger_feedback(), 0.9f);
    fx.set_flanger_feedback(-0.5f);
    EXPECT_FLOAT_EQ(fx.flanger_feedback(), 0.0f);

    fx.set_phaser_wet(2.0f);
    EXPECT_FLOAT_EQ(fx.phaser_wet(), 1.0f);
    fx.set_phaser_rate_hz(100.0f);
    EXPECT_FLOAT_EQ(fx.phaser_rate_hz(), 8.0f);
    fx.set_phaser_depth(5.0f);
    EXPECT_FLOAT_EQ(fx.phaser_depth(), 1.0f);
    fx.set_phaser_feedback(1.5f);
    EXPECT_FLOAT_EQ(fx.phaser_feedback(), 0.9f);
}

TEST(FxModulationArguments, ValuesThatAreNotFiniteBecomeTheLowEnd) {
    phairdj::DeckFx fx;

    const float nan_value = std::numeric_limits<float>::quiet_NaN();
    fx.set_flanger_wet(nan_value);
    EXPECT_FLOAT_EQ(fx.flanger_wet(), 0.0f);
    fx.set_flanger_rate_hz(nan_value);
    EXPECT_FLOAT_EQ(fx.flanger_rate_hz(), 0.05f);
    fx.set_flanger_depth(nan_value);
    EXPECT_FLOAT_EQ(fx.flanger_depth(), 0.0f);
    fx.set_flanger_feedback(nan_value);
    EXPECT_FLOAT_EQ(fx.flanger_feedback(), 0.0f);
    fx.set_phaser_wet(nan_value);
    EXPECT_FLOAT_EQ(fx.phaser_wet(), 0.0f);
    fx.set_phaser_rate_hz(nan_value);
    EXPECT_FLOAT_EQ(fx.phaser_rate_hz(), 0.05f);
    fx.set_phaser_depth(nan_value);
    EXPECT_FLOAT_EQ(fx.phaser_depth(), 0.0f);
    fx.set_phaser_feedback(nan_value);
    EXPECT_FLOAT_EQ(fx.phaser_feedback(), 0.0f);
}

// ---------------------------------------------------------------------------
// Stability
// ---------------------------------------------------------------------------

TEST(FxModulationStability, TheOutputStaysFinite) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);
    fx.set_flanger_wet(1.0f);
    fx.set_flanger_rate_hz(8.0f);
    fx.set_flanger_depth(1.0f);
    fx.set_flanger_feedback(0.9f);
    fx.set_phaser_wet(1.0f);
    fx.set_phaser_rate_hz(8.0f);
    fx.set_phaser_depth(1.0f);
    fx.set_phaser_feedback(0.9f);

    std::vector<float> signal(kTestFrames * 2, 0.25f);
    fx.process(signal.data(), kTestFrames);

    for (const float sample : signal) {
        EXPECT_TRUE(std::isfinite(sample));
    }
    EXPECT_LT(peak_of(signal), 100.0f);
}
