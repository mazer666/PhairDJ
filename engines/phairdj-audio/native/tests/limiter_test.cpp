// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * limiter_test.cpp — Tests for the smooth peak limiter (MIXER-005).
 *
 * The limiter replaced a brick-wall hard clipper.  These tests show that an
 * overdriven sine is limited below the ceiling without the flat tops a
 * hard clipper produces, and that the gain recovers smoothly afterwards.
 */

#include "limiter.hpp"
#include "engine_defaults.hpp"

#include <gtest/gtest.h>

#include <cmath>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/// Longest run of bit-identical consecutive samples.
std::size_t longest_flat_run(const std::vector<float>& samples) {
    std::size_t longest = 0;
    std::size_t run = 0;
    for (std::size_t i = 1; i < samples.size(); ++i) {
        if (samples[i] == samples[i - 1]) {
            ++run;
            longest = std::max(longest, run);
        } else {
            run = 0;
        }
    }
    return longest;
}

/// A sine wave with the given frequency and amplitude.
std::vector<float> make_sine(float frequency, float amplitude,
                             std::size_t frames) {
    std::vector<float> out(frames * 2);
    for (std::size_t i = 0; i < frames; ++i) {
        const float phase = 2.0f * 3.14159265358979f *
                            static_cast<float>(frequency) *
                            static_cast<float>(i) / static_cast<float>(kSampleRate);
        out[i * 2]     = amplitude * std::sin(phase);
        out[i * 2 + 1] = amplitude * std::sin(phase);
    }
    return out;
}

} // namespace

TEST(Limiter, OverdrivenSineStaysBelowTheCeiling) {
    phairdj::PeakLimiter limiter;
    limiter.configure(kSampleRate);

    // Three times over the ceiling — a hard clipper would flatten the top.
    auto samples = make_sine(1000.0f, 3.0f, kSampleRate / 2);
    limiter.process(samples.data(), kSampleRate / 2);

    float peak = 0.0f;
    for (float v : samples) peak = std::max(peak, std::fabs(v));
    EXPECT_LE(peak, phairdj::defaults::LIMITER_CEILING + 1e-4f);
}

TEST(Limiter, OverdrivenSineHasNoFlatTop) {
    phairdj::PeakLimiter limiter;
    limiter.configure(kSampleRate);

    auto samples = make_sine(1000.0f, 3.0f, kSampleRate / 2);
    limiter.process(samples.data(), kSampleRate / 2);

    // A hard clipper produces a long plateau of identical samples at the
    // ceiling; the smooth limiter rounds the peak instead.
    const std::size_t flat_run = longest_flat_run(samples);
    EXPECT_LE(flat_run, 6u);
}

TEST(Limiter, ReducesTheLevelOfAnOverdrivenSignal) {
    phairdj::PeakLimiter limiter;
    limiter.configure(kSampleRate);

    auto samples = make_sine(1000.0f, 3.0f, kSampleRate / 2);
    double input_energy = 0.0;
    for (float v : samples) input_energy += static_cast<double>(v) * v;

    limiter.process(samples.data(), kSampleRate / 2);

    double output_energy = 0.0;
    for (float v : samples) output_energy += static_cast<double>(v) * v;
    EXPECT_LT(output_energy, input_energy);
}

TEST(Limiter, RecoversTheGainAfterTheLoudPart) {
    phairdj::PeakLimiter limiter;
    limiter.configure(kSampleRate);

    // Two seconds of overdriven signal, then two seconds of quiet signal.
    auto samples = make_sine(1000.0f, 3.0f, kSampleRate * 2);
    auto quiet   = make_sine(1000.0f, 0.1f, kSampleRate * 2);
    samples.insert(samples.end(), quiet.begin(), quiet.end());

    limiter.process(samples.data(), kSampleRate * 4);

    // The quiet tail must come out nearly unchanged: the gain has released.
    const std::size_t quiet_offset = quiet.size();
    const std::size_t tail_start   = quiet_offset + static_cast<std::size_t>(kSampleRate) * 2;
    float worst = 0.0f;
    for (std::size_t i = tail_start; i < samples.size(); ++i) {
        worst = std::max(worst, std::fabs(samples[i] - quiet[i - quiet_offset]));
    }
    EXPECT_LT(worst, 0.02f);
}

TEST(Limiter, QuietSignalIsUntouched) {
    phairdj::PeakLimiter limiter;
    limiter.configure(kSampleRate);

    auto samples = make_sine(1000.0f, 0.2f, 4096);
    auto original = samples;
    limiter.process(samples.data(), 4096);

    for (std::size_t i = 0; i < samples.size(); ++i) {
        EXPECT_NEAR(samples[i], original[i], 1e-4f);
    }
}
