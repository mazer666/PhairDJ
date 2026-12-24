// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * loudness_test.cpp — Tests of the K-weighted loudness measurement.
 *
 * The meter is checked against signals with a known loudness:
 *
 *   - a sine at -6 dBFS and a sine at -18 dBFS must differ by 12 LU,
 *   - silence must not produce NaN or infinity,
 *   - the true peak must find the peak of a sine between two samples.
 */

#include "loudness.hpp"
#include "phairdj_engine.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <stdexcept>
#include <string>
#include <vector>

#include <gtest/gtest.h>

namespace {

/** Sample rate the tests use. */
constexpr uint32_t kSampleRate = 48000;

/** Frequency of the sine wave the tests use (1 kHz). */
constexpr double kToneFrequency = 1000.0;

/** Amplitude of a sine at -6 dBFS. */
constexpr double kLoudAmplitude = 0.5011872336272722;   // 10^(-6/20)

/** Amplitude of a sine at -18 dBFS. */
constexpr double kQuietAmplitude = 0.12589254117941673; // 10^(-18/20)

/** Build a stereo sine wave of `seconds` length. */
std::vector<float> sine_wave(double amplitude, double seconds) {
    const auto frames = static_cast<uint32_t>(seconds * kSampleRate);
    std::vector<float> samples(static_cast<std::size_t>(frames) * 2);
    for (uint32_t frame = 0; frame < frames; ++frame) {
        const double phase = 2.0 * M_PI * kToneFrequency *
                             static_cast<double>(frame) /
                             static_cast<double>(kSampleRate);
        const float value = static_cast<float>(amplitude * std::sin(phase));
        samples[static_cast<std::size_t>(frame) * 2] = value;
        samples[static_cast<std::size_t>(frame) * 2 + 1] = value;
    }
    return samples;
}

/** Measure a signal with a fresh meter. */
phairdj::LoudnessMeasurement measure(const std::vector<float>& samples) {
    phairdj::LoudnessMeter meter(kSampleRate);
    meter.process(samples.data(), static_cast<uint32_t>(samples.size() / 2));
    return meter.finish();
}

} // namespace

TEST(LoudnessTest, a_sine_is_measured_with_a_finite_loudness) {
    const std::vector<float> samples = sine_wave(kLoudAmplitude, 2.0);

    const phairdj::LoudnessMeasurement result = measure(samples);

    ASSERT_TRUE(result.has_signal);
    EXPECT_TRUE(std::isfinite(result.integrated_lufs));
    // A -6 dBFS sine in two channels is about -6.7 LUFS without the
    // K-weighting; the weighting adds 0.67 dB at 1 kHz, so the measured
    // value sits at about -6.0 LUFS.
    EXPECT_NEAR(result.integrated_lufs, -6.0f, 0.4f);
}

TEST(LoudnessTest, twelve_decibels_of_level_are_twelve_lu) {
    const phairdj::LoudnessMeasurement loud =
        measure(sine_wave(kLoudAmplitude, 2.0));
    const phairdj::LoudnessMeasurement quiet =
        measure(sine_wave(kQuietAmplitude, 2.0));

    ASSERT_TRUE(loud.has_signal);
    ASSERT_TRUE(quiet.has_signal);
    EXPECT_NEAR(loud.integrated_lufs - quiet.integrated_lufs, 12.0f, 0.1f);
}

TEST(LoudnessTest, silence_reports_finite_values) {
    const std::vector<float> silence(48000 * 2, 0.0f);

    const phairdj::LoudnessMeasurement result = measure(silence);

    EXPECT_FALSE(result.has_signal);
    EXPECT_TRUE(std::isfinite(result.integrated_lufs));
    EXPECT_TRUE(std::isfinite(result.peak_dbfs));
    EXPECT_TRUE(std::isfinite(result.true_peak_dbfs));
    EXPECT_EQ(result.integrated_lufs, phairdj::SILENCE_LUFS);
    EXPECT_LE(result.peak_dbfs, -100.0f);
    EXPECT_LE(result.true_peak_dbfs, -100.0f);
}

TEST(LoudnessTest, the_sample_peak_of_a_sine_is_its_amplitude) {
    const std::vector<float> samples = sine_wave(kLoudAmplitude, 1.0);

    const phairdj::LoudnessMeasurement result = measure(samples);

    EXPECT_NEAR(result.peak_dbfs, -6.0f, 0.2f);
    // The true peak may not be smaller than the sample peak.
    EXPECT_GE(result.true_peak_dbfs, result.peak_dbfs - 0.05f);
    EXPECT_LE(result.true_peak_dbfs, 0.5f);
}

TEST(LoudnessTest, the_true_peak_finds_a_peak_between_two_samples) {
    // A 6 kHz sine that is sampled half a sample away from its peak: the
    // sample peak stays 0.7 dB below the amplitude, the true peak
    // reaches it.
    const uint32_t frames = 48000;
    std::vector<float> samples(static_cast<std::size_t>(frames) * 2, 0.0f);
    for (uint32_t frame = 0; frame < frames; ++frame) {
        const double phase = 2.0 * M_PI * 6000.0 *
                             (static_cast<double>(frame) + 0.5) /
                             static_cast<double>(kSampleRate);
        const float value = static_cast<float>(kLoudAmplitude * std::sin(phase));
        samples[static_cast<std::size_t>(frame) * 2] = value;
        samples[static_cast<std::size_t>(frame) * 2 + 1] = value;
    }

    const phairdj::LoudnessMeasurement result = measure(samples);

    EXPECT_GT(result.true_peak_dbfs, result.peak_dbfs + 0.3f);
    EXPECT_NEAR(result.true_peak_dbfs, -6.0f, 0.4f);
}

TEST(LoudnessTest, a_short_file_carries_no_measurement) {
    const std::vector<float> samples = sine_wave(kLoudAmplitude, 0.1);

    const phairdj::LoudnessMeasurement result = measure(samples);

    EXPECT_FALSE(result.has_signal);
    EXPECT_TRUE(std::isfinite(result.integrated_lufs));
}

TEST(LoudnessTest, the_measurement_is_deterministic) {
    const std::vector<float> samples = sine_wave(kLoudAmplitude, 1.5);

    const phairdj::LoudnessMeasurement first = measure(samples);
    const phairdj::LoudnessMeasurement second = measure(samples);

    EXPECT_EQ(first.integrated_lufs, second.integrated_lufs);
    EXPECT_EQ(first.peak_dbfs, second.peak_dbfs);
    EXPECT_EQ(first.true_peak_dbfs, second.true_peak_dbfs);
}

// ---------------------------------------------------------------------------
// The C ABI of the file analysis
// ---------------------------------------------------------------------------

namespace {

/// Write a little-endian 16-bit PCM stereo WAV file with a sine wave.
std::filesystem::path write_sine_wav(const std::string& name, double amplitude,
                                     double seconds) {
    const std::filesystem::path path =
        std::filesystem::temp_directory_path() / name;
    std::ofstream out(path, std::ios::binary);
    if (!out) throw std::runtime_error("cannot open WAV file for writing");

    const auto frames = static_cast<uint32_t>(seconds * kSampleRate);
    const auto u32 = [](uint32_t v) {
        return std::vector<char>{ static_cast<char>(v & 0xFF),
                                  static_cast<char>((v >> 8) & 0xFF),
                                  static_cast<char>((v >> 16) & 0xFF),
                                  static_cast<char>((v >> 24) & 0xFF) };
    };
    const auto u16 = [](uint16_t v) {
        return std::vector<char>{ static_cast<char>(v & 0xFF),
                                  static_cast<char>((v >> 8) & 0xFF) };
    };
    const auto write = [&out](const std::vector<char>& bytes) {
        out.write(bytes.data(), static_cast<std::streamsize>(bytes.size()));
    };

    write({ 'R', 'I', 'F', 'F' });
    write(u32(36 + frames * 4));
    write({ 'W', 'A', 'V', 'E' });
    write({ 'f', 'm', 't', ' ' });
    write(u32(16));
    write(u16(1));
    write(u16(2));
    write(u32(kSampleRate));
    write(u32(kSampleRate * 4));
    write(u16(4));
    write(u16(16));
    write({ 'd', 'a', 't', 'a' });
    write(u32(frames * 4));

    for (uint32_t frame = 0; frame < frames; ++frame) {
        const double phase = 2.0 * M_PI * kToneFrequency *
                             static_cast<double>(frame) /
                             static_cast<double>(kSampleRate);
        const auto value = static_cast<int16_t>(std::lround(
            std::clamp(amplitude * std::sin(phase), -1.0, 1.0) * 32767.0));
        write(u16(static_cast<uint16_t>(value)));
        write(u16(static_cast<uint16_t>(value)));
    }
    return path;
}

/// The loudness the C ABI reports for a file.
struct AbiLoudness {
    float integrated_lufs = 0.0f;
    float peak_dbfs = 0.0f;
    float true_peak_dbfs = 0.0f;
};

AbiLoudness analyse_loudness(const std::filesystem::path& path) {
    float bpm = 0.0f;
    uint64_t first_beat = 0;
    uint32_t rate = 0;
    uint64_t frames = 0;
    int reliable = 0;
    AbiLoudness result;

    const PhairdjResult status = phairdj_engine_analyse_file(
        path.c_str(), &bpm, &first_beat, &rate, &frames, &reliable,
        &result.integrated_lufs, &result.peak_dbfs, &result.true_peak_dbfs);
    EXPECT_EQ(status, PhairdjResult_Ok);
    return result;
}

} // namespace

TEST(LoudnessAbiTest, the_analysis_reports_the_loudness_of_a_file) {
    const std::filesystem::path path =
        write_sine_wav("phairdj_loudness_abi.wav", kLoudAmplitude, 2.0);

    const AbiLoudness loud = analyse_loudness(path);

    EXPECT_TRUE(std::isfinite(loud.integrated_lufs));
    EXPECT_NEAR(loud.integrated_lufs, -6.0f, 0.5f);
    EXPECT_NEAR(loud.peak_dbfs, -6.0f, 0.3f);
    EXPECT_GE(loud.true_peak_dbfs, loud.peak_dbfs - 0.05f);

    std::error_code ec;
    std::filesystem::remove(path, ec);
}

TEST(LoudnessAbiTest, twelve_decibels_of_level_are_twelve_lu) {
    const std::filesystem::path loud_path =
        write_sine_wav("phairdj_loudness_abi_loud.wav", kLoudAmplitude, 2.0);
    const std::filesystem::path quiet_path =
        write_sine_wav("phairdj_loudness_abi_quiet.wav", kQuietAmplitude, 2.0);

    const AbiLoudness loud = analyse_loudness(loud_path);
    const AbiLoudness quiet = analyse_loudness(quiet_path);

    EXPECT_NEAR(loud.integrated_lufs - quiet.integrated_lufs, 12.0f, 0.2f);

    std::error_code ec;
    std::filesystem::remove(loud_path, ec);
    std::filesystem::remove(quiet_path, ec);
}

TEST(LoudnessAbiTest, silence_does_not_produce_nan_or_infinity) {
    const std::filesystem::path path =
        write_sine_wav("phairdj_loudness_abi_silence.wav", 0.0, 2.0);

    const AbiLoudness result = analyse_loudness(path);

    EXPECT_TRUE(std::isfinite(result.integrated_lufs));
    EXPECT_TRUE(std::isfinite(result.peak_dbfs));
    EXPECT_TRUE(std::isfinite(result.true_peak_dbfs));

    std::error_code ec;
    std::filesystem::remove(path, ec);
}
