// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * waveform_file_test.cpp — Tests of the path-bound waveform computation.
 *
 * The function `phairdj_engine_compute_waveform_file` measures a file the
 * caller names, without a deck and without an engine instance.  The tests
 * write a real WAV file and check that:
 *
 *   - the peaks of the file are the peaks of the signal that was written,
 *   - the sample rate of the file is reported,
 *   - a path that does not exist is reported as an I/O error,
 *   - a request without bins is rejected as an invalid argument.
 */

#include "phairdj_engine.h"

#include <gtest/gtest.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <stdexcept>
#include <string>
#include <vector>

namespace {

/// Sample rate the test file uses.
constexpr uint32_t kSampleRate = 44100;

/// Write a little-endian 16-bit PCM stereo WAV file.
void write_wav(const std::filesystem::path& path,
               const std::vector<float>& mono,
               uint32_t sample_rate) {
    std::ofstream out(path, std::ios::binary);
    if (!out) throw std::runtime_error("cannot open WAV file for writing");

    const auto frames = static_cast<uint32_t>(mono.size());
    const uint32_t data_bytes = frames * 4;   // 2 channels * 2 bytes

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
    write(u32(36 + data_bytes));
    write({ 'W', 'A', 'V', 'E' });
    write({ 'f', 'm', 't', ' ' });
    write(u32(16));                // size of the format chunk
    write(u16(1));                 // PCM
    write(u16(2));                 // channels
    write(u32(sample_rate));
    write(u32(sample_rate * 4));   // byte rate
    write(u16(4));                 // block align
    write(u16(16));                // bits per sample
    write({ 'd', 'a', 't', 'a' });
    write(u32(data_bytes));

    for (float sample : mono) {
        const float clamped = std::clamp(sample, -1.0f, 1.0f);
        const auto value = static_cast<int16_t>(
            std::lround(static_cast<double>(clamped) * 32767.0));
        write(u16(static_cast<uint16_t>(value)));
        write(u16(static_cast<uint16_t>(value)));
    }
}

/// A WAV file written to a temporary path; removed on destruction.
class TempWaveFile {
public:
    TempWaveFile(const std::string& name, const std::vector<float>& mono,
                 uint32_t sample_rate) {
        path_ = std::filesystem::temp_directory_path() / name;
        write_wav(path_, mono, sample_rate);
    }

    ~TempWaveFile() {
        std::error_code ec;
        std::filesystem::remove(path_, ec);
    }

    std::string path() const { return path_.string(); }

private:
    std::filesystem::path path_;
};

/** A signal that is loud in the first half and silent in the second half. */
std::vector<float> loud_then_silent() {
    std::vector<float> mono(kSampleRate, 0.0f);
    for (uint32_t frame = 0; frame < kSampleRate / 2; ++frame) {
        mono[frame] = 0.5f;
    }
    return mono;
}

} // namespace

TEST(WaveformFileTest, the_peaks_of_a_file_are_measured_without_a_deck) {
    const TempWaveFile file("phairdj_waveform_file.wav", loud_then_silent(),
                            kSampleRate);

    constexpr uint32_t kBins = 4;
    std::vector<float> peaks_min(kBins, 0.0f);
    std::vector<float> peaks_max(kBins, 0.0f);
    uint32_t sample_rate = 0;

    const PhairdjResult result = phairdj_engine_compute_waveform_file(
        file.path().c_str(), kBins, peaks_min.data(), peaks_max.data(),
        &sample_rate);

    ASSERT_EQ(result, PhairdjResult_Ok);
    EXPECT_EQ(sample_rate, kSampleRate);

    // The first half of the file carries the signal, the second half is
    // silent — the peaks must tell the two halves apart.
    EXPECT_NEAR(peaks_max[0], 0.5f, 0.01f);
    EXPECT_NEAR(peaks_min[0], -0.5f, 0.01f);
    EXPECT_NEAR(peaks_max[3], 0.0f, 0.001f);
    EXPECT_NEAR(peaks_min[3], 0.0f, 0.001f);
}

TEST(WaveformFileTest, a_file_that_does_not_exist_is_an_io_error) {
    const std::string missing =
        (std::filesystem::temp_directory_path() / "phairdj_waveform_missing.wav")
            .string();

    std::vector<float> peaks_min(4, 0.0f);
    std::vector<float> peaks_max(4, 0.0f);
    uint32_t sample_rate = 0;

    const PhairdjResult result = phairdj_engine_compute_waveform_file(
        missing.c_str(), 4, peaks_min.data(), peaks_max.data(), &sample_rate);

    EXPECT_EQ(result, PhairdjResult_Io);
}

TEST(WaveformFileTest, a_request_without_bins_is_an_invalid_argument) {
    const TempWaveFile file("phairdj_waveform_no_bins.wav", loud_then_silent(),
                            kSampleRate);

    std::vector<float> peaks_min(1, 0.0f);
    std::vector<float> peaks_max(1, 0.0f);
    uint32_t sample_rate = 0;

    const PhairdjResult result = phairdj_engine_compute_waveform_file(
        file.path().c_str(), 0, peaks_min.data(), peaks_max.data(), &sample_rate);

    EXPECT_EQ(result, PhairdjResult_InvalidArg);
}

TEST(WaveformFileTest, the_sample_rate_may_be_left_out) {
    const TempWaveFile file("phairdj_waveform_without_rate.wav",
                            loud_then_silent(), kSampleRate);

    constexpr uint32_t kBins = 2;
    std::vector<float> peaks_min(kBins, 0.0f);
    std::vector<float> peaks_max(kBins, 0.0f);

    const PhairdjResult result = phairdj_engine_compute_waveform_file(
        file.path().c_str(), kBins, peaks_min.data(), peaks_max.data(), nullptr);

    EXPECT_EQ(result, PhairdjResult_Ok);
    EXPECT_NEAR(peaks_max[0], 0.5f, 0.01f);
}
