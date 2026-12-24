// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * bpm_test.cpp — BPM detection sanity tests.
 *
 * Generates a synthetic click track at a known BPM and checks that the
 * detector recovers the tempo within ±2 BPM tolerance.
 *
 * The second half of the file exercises the offline file analysis of the C
 * ABI (`phairdj_engine_analyse_file`): the click track is written to a real
 * WAV file, analysed from disk and analysed a second time to prove that the
 * result is reproducible bit by bit (AC-M4-07).
 */

#include "bpm.hpp"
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

using phairdj::detect_bpm;
using phairdj::build_beatgrid;

namespace {

/// Generate a synthetic stereo click-track at `bpm` for `seconds` seconds.
std::vector<float> make_click_track(float bpm, float seconds, uint32_t sr) {
    const auto frames = static_cast<uint64_t>(seconds * static_cast<float>(sr));
    std::vector<float> samples(frames * 2, 0.0f);

    const double beat_frames = 60.0 / static_cast<double>(bpm) *
                               static_cast<double>(sr);
    const uint32_t click_len = sr / 100;   // 10 ms click

    for (double pos = 0; pos < static_cast<double>(frames);
         pos += beat_frames) {
        const auto start = static_cast<uint64_t>(pos);
        for (uint32_t i = 0; i < click_len && (start + i) < frames; ++i) {
            // Decaying impulse on both channels.
            const float v = std::exp(-static_cast<float>(i) / 50.0f) * 0.8f;
            samples[(start + i) * 2]     = v;
            samples[(start + i) * 2 + 1] = v;
        }
    }
    return samples;
}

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
    write(u32(16));            // size of the format chunk
    write(u16(1));             // PCM
    write(u16(2));             // channels
    write(u32(sample_rate));
    write(u32(sample_rate * 4));  // byte rate
    write(u16(4));             // block align
    write(u16(16));            // bits per sample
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

/// A click track written to a temporary WAV file; removed on destruction.
class TempClickTrack {
public:
    TempClickTrack(const std::string& name, float bpm, float seconds,
                   uint32_t sample_rate) {
        path_ = std::filesystem::temp_directory_path() / name;

        // The mono signal is built first, then written as stereo.
        const auto frames = static_cast<uint64_t>(seconds *
                                                  static_cast<float>(sample_rate));
        std::vector<float> mono(frames, 0.0f);
        const double beat_frames = 60.0 / static_cast<double>(bpm) *
                                   static_cast<double>(sample_rate);
        const uint32_t click_len = sample_rate / 100;
        for (double pos = 0; pos < static_cast<double>(frames);
             pos += beat_frames) {
            const auto start = static_cast<uint64_t>(pos);
            for (uint32_t i = 0; i < click_len && (start + i) < frames; ++i) {
                mono[start + i] = std::exp(-static_cast<float>(i) / 50.0f) * 0.8f;
            }
        }
        write_wav(path_, mono, sample_rate);
    }

    ~TempClickTrack() {
        std::error_code ec;
        std::filesystem::remove(path_, ec);
    }

    TempClickTrack(const TempClickTrack&) = delete;
    TempClickTrack& operator=(const TempClickTrack&) = delete;

    const std::filesystem::path& path() const { return path_; }

private:
    std::filesystem::path path_;
};

/// The values the offline analysis reports for a file.
struct Analysis {
    float    bpm = 0.0f;
    uint64_t first_beat_frame = 0;
    uint32_t sample_rate = 0;
    uint64_t total_frames = 0;
    bool     reliable = false;
};

/// Run the offline analysis on a file.
Analysis analyse_file(const std::filesystem::path& path) {
    Analysis result;
    int reliable = 0;
    const PhairdjResult status = phairdj_engine_analyse_file(
        path.c_str(),
        &result.bpm,
        &result.first_beat_frame,
        &result.sample_rate,
        &result.total_frames,
        &reliable,
        nullptr,
        nullptr,
        nullptr);
    EXPECT_EQ(status, PhairdjResult_Ok);
    result.reliable = reliable != 0;
    return result;
}

} // namespace

TEST(Bpm, Detect120Bpm) {
    constexpr uint32_t SR = 44100;
    auto pcm = make_click_track(120.0f, 20.0f, SR);
    auto res = detect_bpm(pcm.data(), pcm.size() / 2, SR);
    EXPECT_NEAR(res.bpm, 120.0f, 2.0f);
    EXPECT_TRUE(res.reliable);
    EXPECT_GT(res.markers.size(), 0u);
}

TEST(Bpm, Detect140Bpm) {
    constexpr uint32_t SR = 44100;
    auto pcm = make_click_track(140.0f, 20.0f, SR);
    auto res = detect_bpm(pcm.data(), pcm.size() / 2, SR);
    EXPECT_NEAR(res.bpm, 140.0f, 2.0f);
}

TEST(Bpm, Detect95Bpm) {
    constexpr uint32_t SR = 44100;
    auto pcm = make_click_track(95.0f, 20.0f, SR);
    auto res = detect_bpm(pcm.data(), pcm.size() / 2, SR);
    EXPECT_NEAR(res.bpm, 95.0f, 2.0f);
}

TEST(Bpm, BuildBeatgridProducesEvenlySpacedMarkers) {
    auto markers = build_beatgrid(120.0f, 0, 44100 * 10, 44100);
    ASSERT_GT(markers.size(), 1u);
    const auto delta = markers[1].frame - markers[0].frame;
    EXPECT_NEAR(static_cast<double>(delta), 22050.0, 5.0);
}

TEST(Bpm, ShortInputDoesNotCrash) {
    std::vector<float> tiny(100, 0.0f);
    auto res = detect_bpm(tiny.data(), 50, 44100);
    EXPECT_FALSE(res.reliable);
    EXPECT_GT(res.bpm, 0.0f);
}

// ---------------------------------------------------------------------------
// Offline file analysis (C ABI)
// ---------------------------------------------------------------------------

TEST(FileAnalysis, RecoversTheTempoOfAClickTrack) {
    TempClickTrack track("phairdj_analysis_120.wav", 120.0f, 20.0f, 44100);

    const Analysis result = analyse_file(track.path());

    EXPECT_NEAR(result.bpm, 120.0f, 2.0f);
    EXPECT_TRUE(result.reliable);
    EXPECT_EQ(result.sample_rate, 44100u);
    EXPECT_EQ(result.total_frames, static_cast<uint64_t>(44100) * 20);
    // The first beat must lie inside the first beat period of the track.
    EXPECT_GT(result.first_beat_frame, 0u);
    EXPECT_LT(result.first_beat_frame, static_cast<uint64_t>(44100));
}

TEST(FileAnalysis, RecoversTheTempoOfAFastClickTrack) {
    TempClickTrack track("phairdj_analysis_128.wav", 128.0f, 20.0f, 44100);

    const Analysis result = analyse_file(track.path());

    EXPECT_NEAR(result.bpm, 128.0f, 2.0f);
    EXPECT_TRUE(result.reliable);
}

TEST(FileAnalysis, IsDeterministic) {
    TempClickTrack track("phairdj_analysis_deterministic.wav", 120.0f, 20.0f, 44100);

    const Analysis first  = analyse_file(track.path());
    const Analysis second = analyse_file(track.path());

    // Bit-identical result in two consecutive runs (AC-M4-07).
    EXPECT_EQ(first.bpm, second.bpm);
    EXPECT_EQ(first.first_beat_frame, second.first_beat_frame);
    EXPECT_EQ(first.sample_rate, second.sample_rate);
    EXPECT_EQ(first.total_frames, second.total_frames);
    EXPECT_EQ(first.reliable, second.reliable);
}

TEST(FileAnalysis, RefusesNullArguments) {
    float bpm = 0.0f;
    uint64_t first_beat = 0;
    uint32_t rate = 0;
    uint64_t frames = 0;
    int reliable = 0;

    EXPECT_EQ(phairdj_engine_analyse_file(nullptr, &bpm, &first_beat, &rate,
                                           &frames, &reliable, nullptr, nullptr,
                                           nullptr),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_analyse_file("track.wav", nullptr, &first_beat,
                                           &rate, &frames, &reliable, nullptr,
                                           nullptr, nullptr),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_analyse_file("track.wav", &bpm, nullptr, &rate,
                                           &frames, &reliable, nullptr, nullptr,
                                           nullptr),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_analyse_file("track.wav", &bpm, &first_beat,
                                           nullptr, &frames, &reliable, nullptr,
                                           nullptr, nullptr),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_analyse_file("track.wav", &bpm, &first_beat, &rate,
                                           nullptr, &reliable, nullptr, nullptr,
                                           nullptr),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_analyse_file("track.wav", &bpm, &first_beat, &rate,
                                           &frames, nullptr, nullptr, nullptr,
                                           nullptr),
              PhairdjResult_InvalidArg);
}

TEST(FileAnalysis, ReportsAnIoErrorForAMissingFile) {
    const std::filesystem::path missing =
        std::filesystem::temp_directory_path() / "phairdj_analysis_missing.wav";
    std::error_code ec;
    std::filesystem::remove(missing, ec);

    float bpm = 0.0f;
    uint64_t first_beat = 0;
    uint32_t rate = 0;
    uint64_t frames = 0;
    int reliable = 0;

    EXPECT_EQ(phairdj_engine_analyse_file(missing.c_str(), &bpm, &first_beat,
                                           &rate, &frames, &reliable, nullptr,
                                           nullptr, nullptr),
              PhairdjResult_Io);
}
