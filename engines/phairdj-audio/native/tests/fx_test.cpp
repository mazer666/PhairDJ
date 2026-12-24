// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * fx_test.cpp — Tests for the DJ effects of the native engine.
 *
 * Covered behaviour:
 *   - the echo produces a tail at the delay time after an impulse
 *   - the reverb produces a tail after an impulse
 *   - a wet mix of 0.0 leaves the signal untouched (bypass fast path)
 *   - the arguments of every setter are clamped into the accepted range
 *
 * The tests drive the effect chain directly, so they need neither an audio
 * device nor a loaded file.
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
constexpr uint32_t kTestFrames = 8192;

/** Length of the click that is fed into the effects. */
constexpr uint32_t kBurstFrames = 8;

/**
 * A signal of silence with a short click at the beginning.
 *
 * The click is a burst and not a single sample: a fractional delay reads
 * between two samples, so a single sample would be split over two output
 * samples and the level of the tail would not be comparable.
 */
std::vector<float> impulse_signal(uint32_t frames, float amplitude = 1.0f) {
    std::vector<float> signal(frames * 2, 0.0f);
    for (uint32_t frame = 0; frame < kBurstFrames && frame < frames; ++frame) {
        signal[frame * 2]     = amplitude;
        signal[frame * 2 + 1] = amplitude;
    }
    return signal;
}

/**
 * Let the effect settle.
 *
 * The wet mix and the delay time are ramped, so the effect needs a moment
 * before its geometry is exact.
 */
void warm_up(phairdj::DeckFx& fx) {
    std::vector<float> silence(kTestFrames * 2, 0.0f);
    fx.process(silence.data(), kTestFrames);
}

/** Largest absolute sample of a signal. */
float peak_of(const std::vector<float>& signal) {
    float peak = 0.0f;
    for (const float sample : signal) peak = std::max(peak, std::fabs(sample));
    return peak;
}

/** Largest absolute sample between two frame positions (interleaved). */
float peak_between(const std::vector<float>& signal, uint32_t first, uint32_t last) {
    float peak = 0.0f;
    for (uint32_t frame = first; frame < last && (frame * 2 + 1) < signal.size(); ++frame) {
        peak = std::max(peak, std::fabs(signal[frame * 2]));
        peak = std::max(peak, std::fabs(signal[frame * 2 + 1]));
    }
    return peak;
}

// ---------------------------------------------------------------------------
// Echo
// ---------------------------------------------------------------------------

TEST(FxEcho, TailAppearsAfterTheDelayTime) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);
    fx.set_echo_wet(1.0f);
    fx.set_echo_feedback(0.0f);
    fx.set_echo_delay_ms(100.0f);
    warm_up(fx);

    std::vector<float> signal = impulse_signal(kTestFrames);
    fx.process(signal.data(), kTestFrames);

    const uint32_t delay_frames = 4410;  // 100 ms at 44.1 kHz

    // Before the delay time has passed only the dry click is there.
    const float before = peak_between(signal, kBurstFrames, delay_frames - 200);
    EXPECT_LT(before, 1e-4f);

    // Behind the delay time the click is repeated.
    const float after = peak_between(signal, delay_frames, delay_frames + 200);
    EXPECT_GT(after, 0.5f);
}

TEST(FxEcho, FeedbackRepeatsTheTail) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);
    fx.set_echo_wet(1.0f);
    fx.set_echo_feedback(0.5f);
    fx.set_echo_delay_ms(50.0f);
    warm_up(fx);

    std::vector<float> signal = impulse_signal(kTestFrames);
    fx.process(signal.data(), kTestFrames);

    const uint32_t delay_frames = 2205;  // 50 ms at 44.1 kHz

    // The first repetition is the dry click.
    const float first = peak_between(signal, delay_frames, delay_frames + 200);
    EXPECT_GT(first, 0.5f);

    // The feedback path repeats the tail once more, a delay time later.
    const float second = peak_between(signal, 2 * delay_frames, 2 * delay_frames + 200);
    EXPECT_GT(second, 0.1f);
    EXPECT_LT(second, first);
}

// ---------------------------------------------------------------------------
// Reverb
// ---------------------------------------------------------------------------

TEST(FxReverb, TailFollowsTheImpulse) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);
    fx.set_reverb_wet(1.0f);
    fx.set_reverb_decay(0.8f);

    std::vector<float> signal = impulse_signal(kTestFrames);
    fx.process(signal.data(), kTestFrames);

    // The dry impulse is at the very beginning, the reverb tail follows it.
    const float tail = peak_between(signal, 64, kTestFrames);
    EXPECT_GT(tail, 1e-3f);
}

TEST(FxReverb, LongerDecayKeepsMoreOfTheTail) {
    phairdj::DeckFx short_tail;
    phairdj::DeckFx long_tail;
    short_tail.configure(kSampleRate, 10.0);
    long_tail.configure(kSampleRate, 10.0);
    short_tail.set_reverb_wet(1.0f);
    short_tail.set_reverb_decay(0.2f);
    long_tail.set_reverb_wet(1.0f);
    long_tail.set_reverb_decay(0.95f);
    warm_up(short_tail);
    warm_up(long_tail);

    std::vector<float> short_signal = impulse_signal(kTestFrames);
    std::vector<float> long_signal = impulse_signal(kTestFrames);
    short_tail.process(short_signal.data(), kTestFrames);
    long_tail.process(long_signal.data(), kTestFrames);

    // The tail of the long room is still audible far behind the impulse.
    const uint32_t late = kTestFrames - 512;
    EXPECT_GT(peak_between(long_signal, late, kTestFrames),
              peak_between(short_signal, late, kTestFrames));
}

// ---------------------------------------------------------------------------
// Bypass
// ---------------------------------------------------------------------------

TEST(FxBypass, WetMixOfZeroLeavesTheSignalUntouched) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);
    fx.set_echo_wet(0.0f);
    fx.set_echo_feedback(0.5f);
    fx.set_echo_delay_ms(100.0f);
    fx.set_reverb_wet(0.0f);
    fx.set_reverb_decay(0.8f);

    std::vector<float> signal = impulse_signal(kTestFrames);
    const std::vector<float> original = signal;
    fx.process(signal.data(), kTestFrames);

    for (std::size_t i = 0; i < signal.size(); ++i) {
        EXPECT_FLOAT_EQ(signal[i], original[i]);
    }
    EXPECT_TRUE(fx.is_bypassed());
}

TEST(FxBypass, EffectOpensWhenTheWetMixRises) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);

    std::vector<float> dry = impulse_signal(kTestFrames);
    fx.process(dry.data(), kTestFrames);
    EXPECT_TRUE(fx.is_bypassed());

    fx.set_echo_wet(1.0f);
    fx.set_echo_delay_ms(100.0f);
    EXPECT_FALSE(fx.is_bypassed());
}

// ---------------------------------------------------------------------------
// Argument handling
// ---------------------------------------------------------------------------

TEST(FxArguments, EchoParametersAreClamped) {
    phairdj::DeckFx fx;

    fx.set_echo_wet(2.0f);
    EXPECT_FLOAT_EQ(fx.echo_wet(), 1.0f);
    fx.set_echo_wet(-1.0f);
    EXPECT_FLOAT_EQ(fx.echo_wet(), 0.0f);

    fx.set_echo_feedback(1.5f);
    EXPECT_FLOAT_EQ(fx.echo_feedback(), 0.9f);
    fx.set_echo_feedback(-0.5f);
    EXPECT_FLOAT_EQ(fx.echo_feedback(), 0.0f);

    fx.set_echo_delay_ms(5000.0f);
    EXPECT_FLOAT_EQ(fx.echo_delay_ms(), 1500.0f);
    fx.set_echo_delay_ms(1.0f);
    EXPECT_FLOAT_EQ(fx.echo_delay_ms(), 20.0f);
}

TEST(FxArguments, ReverbParametersAreClamped) {
    phairdj::DeckFx fx;

    fx.set_reverb_wet(2.0f);
    EXPECT_FLOAT_EQ(fx.reverb_wet(), 1.0f);
    fx.set_reverb_wet(-1.0f);
    EXPECT_FLOAT_EQ(fx.reverb_wet(), 0.0f);

    fx.set_reverb_decay(1.5f);
    EXPECT_FLOAT_EQ(fx.reverb_decay(), 0.95f);
    fx.set_reverb_decay(-0.5f);
    EXPECT_FLOAT_EQ(fx.reverb_decay(), 0.0f);
}

TEST(FxArguments, ValuesThatAreNotFiniteBecomeTheLowEnd) {
    phairdj::DeckFx fx;

    const float nan_value = std::numeric_limits<float>::quiet_NaN();
    fx.set_echo_wet(nan_value);
    EXPECT_FLOAT_EQ(fx.echo_wet(), 0.0f);
    fx.set_echo_feedback(nan_value);
    EXPECT_FLOAT_EQ(fx.echo_feedback(), 0.0f);
    fx.set_echo_delay_ms(nan_value);
    EXPECT_FLOAT_EQ(fx.echo_delay_ms(), 20.0f);
    fx.set_reverb_wet(nan_value);
    EXPECT_FLOAT_EQ(fx.reverb_wet(), 0.0f);
    fx.set_reverb_decay(nan_value);
    EXPECT_FLOAT_EQ(fx.reverb_decay(), 0.0f);
}

// ---------------------------------------------------------------------------
// Stability
// ---------------------------------------------------------------------------

TEST(FxStability, TheOutputStaysFinite) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);
    fx.set_echo_wet(1.0f);
    fx.set_echo_feedback(0.9f);
    fx.set_echo_delay_ms(1500.0f);
    fx.set_reverb_wet(1.0f);
    fx.set_reverb_decay(0.95f);

    std::vector<float> signal(kTestFrames * 2, 0.25f);
    fx.process(signal.data(), kTestFrames);

    for (const float sample : signal) {
        EXPECT_TRUE(std::isfinite(sample));
    }
    EXPECT_LT(peak_of(signal), 100.0f);
}

TEST(FxStability, TheDelayStaysInsideTheLine) {
    phairdj::DeckFx fx;
    fx.configure(kSampleRate, 10.0);
    fx.set_echo_wet(1.0f);
    fx.set_echo_delay_ms(1500.0f);

    // The longest delay the engine accepts has to fit into the line at the
    // highest supported sample rate.
    fx.configure(96000.0, 10.0);
    std::vector<float> signal = impulse_signal(kTestFrames);
    fx.process(signal.data(), kTestFrames);
    for (const float sample : signal) {
        EXPECT_TRUE(std::isfinite(sample));
    }
}

} // namespace
