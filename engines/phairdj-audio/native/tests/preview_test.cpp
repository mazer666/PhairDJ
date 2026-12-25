// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * preview_test.cpp — Tests for the library preview.
 *
 * The preview auditions a track of the library on the cue bus.  The
 * expectations are the ones of the feature:
 *
 *   - the preview is audible in the cue bus,
 *   - the preview never reaches the house output,
 *   - neither deck is disturbed by the preview,
 *   - a stop silences the preview at once,
 *   - a new preview replaces the running one cleanly,
 *   - an invalid path is reported instead of crashing.
 *
 * The player itself is tested directly as well, so the expectations do not
 * depend on an audio device: the class that the audio callback uses is the
 * one under test.
 */

#include "phairdj_engine.h"

#include "preview.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <string>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/** Frames of the test track (2 s). */
constexpr uint32_t kLongFrames = 2 * kSampleRate;

/** Level of the first test track. */
constexpr float kLevelA = 0.25f;

/** Level of the second test track. */
constexpr float kLevelB = 0.5f;

std::filesystem::path test_directory() {
    static const std::filesystem::path dir = [] {
        std::filesystem::path p =
            std::filesystem::temp_directory_path() / "phairdj_preview_tests";
        std::filesystem::create_directories(p);
        return p;
    }();
    return dir;
}

void write_u16(std::ofstream& out, uint16_t value) {
    out.write(reinterpret_cast<const char*>(&value), sizeof(value));
}

void write_u32(std::ofstream& out, uint32_t value) {
    out.write(reinterpret_cast<const char*>(&value), sizeof(value));
}

/**
 * Write a 16 bit stereo WAV file with a constant level.
 *
 * A constant signal keeps the expectations independent of the playback
 * position, which matters when a real output device consumes the preview at
 * the same time as the test renders it.
 */
std::string write_dc_wav(const std::string& name, uint32_t frames, float level) {
    const std::filesystem::path path = test_directory() / name;
    std::ofstream out(path, std::ios::binary);
    if (!out) return {};

    const uint32_t data_bytes = frames * 2 * static_cast<uint32_t>(sizeof(int16_t));

    out.write("RIFF", 4);
    write_u32(out, 36u + data_bytes);
    out.write("WAVE", 4);
    out.write("fmt ", 4);
    write_u32(out, 16u);                    // chunk size
    write_u16(out, 1u);                     // PCM
    write_u16(out, 2u);                     // channels
    write_u32(out, kSampleRate);
    write_u32(out, kSampleRate * 2u * 2u);  // byte rate
    write_u16(out, 4u);                     // block align
    write_u16(out, 16u);                    // bits per sample
    out.write("data", 4);
    write_u32(out, data_bytes);

    const auto value = static_cast<int16_t>(
        std::lround(std::clamp(level, -1.0f, 1.0f) * 32767.0f));
    for (uint32_t frame = 0; frame < frames; ++frame) {
        write_u16(out, static_cast<uint16_t>(value));
        write_u16(out, static_cast<uint16_t>(value));
    }
    out.close();
    return path.string();
}

/** Create an engine for the C ABI tests. */
PhairdjEngine* make_engine() {
    PhairdjEngineConfig cfg{};
    cfg.sample_rate = kSampleRate;
    cfg.buffer_size = 128;
    cfg.channel_count = 2;
    return phairdj_engine_create(&cfg);
}

/** Peak of an interleaved stereo buffer. */
float peak_of(const std::vector<float>& buffer) {
    float peak = 0.0f;
    for (const float sample : buffer) peak = std::max(peak, std::fabs(sample));
    return peak;
}

} // namespace

// ---------------------------------------------------------------------------
// The preview player
// ---------------------------------------------------------------------------

TEST(PreviewPlayerTest, PlaysTheDecodedTrack) {
    phairdj::PreviewPlayer preview(kSampleRate);
    const std::string path = write_dc_wav("preview_play.wav", kLongFrames, kLevelA);

    ASSERT_TRUE(preview.start(path));
    EXPECT_TRUE(preview.is_previewing());

    std::vector<float> out(64 * 2, 0.0f);
    preview.mix_into(out.data(), 64);
    EXPECT_NEAR(peak_of(out), kLevelA, 1e-3f);

    preview.stop();
    EXPECT_FALSE(preview.is_previewing());

    std::fill(out.begin(), out.end(), 0.0f);
    preview.mix_into(out.data(), 64);
    EXPECT_FLOAT_EQ(peak_of(out), 0.0f);
}

TEST(PreviewPlayerTest, StopsAtTheEndOfTheDecodedAudio) {
    phairdj::PreviewPlayer preview(kSampleRate);
    const std::string path = write_dc_wav("preview_end.wav", 128, kLevelA);

    ASSERT_TRUE(preview.start(path));

    // More frames than the track holds: the preview must stop there.
    std::vector<float> out((128 + 50) * 2, 0.0f);
    preview.mix_into(out.data(), 128 + 50);

    EXPECT_NEAR(out[0], kLevelA, 1e-3f);
    EXPECT_FLOAT_EQ(out[128 * 2], 0.0f);
    EXPECT_FALSE(preview.is_previewing());
}

TEST(PreviewPlayerTest, AMissingFileIsReported) {
    phairdj::PreviewPlayer preview(kSampleRate);
    EXPECT_FALSE(preview.start((test_directory() / "does_not_exist.wav").string()));
    EXPECT_FALSE(preview.is_previewing());
}

// ---------------------------------------------------------------------------
// The C ABI
// ---------------------------------------------------------------------------

TEST(PreviewCApiTest, PlaysOnTheCueBusAndNotInTheHouseOutput) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    const std::string path = write_dc_wav("preview_cue.wav", kLongFrames, kLevelA);

    EXPECT_EQ(phairdj_engine_is_previewing(engine), 0);
    ASSERT_EQ(phairdj_engine_start_preview(engine, path.c_str()), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_is_previewing(engine), 1);

    // The preview is audible in the cue bus …
    std::vector<float> cue(256 * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_cue_block(engine, cue.data(), 256),
              PhairdjResult_Ok);
    EXPECT_GT(peak_of(cue), 0.1f);

    // … and it never reaches the house output.
    std::vector<float> master(256 * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_block(engine, master.data(), 256),
              PhairdjResult_Ok);
    EXPECT_FLOAT_EQ(peak_of(master), 0.0f);

    phairdj_engine_destroy(engine);
}

TEST(PreviewCApiTest, StopSilencesThePreviewAtOnce) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    const std::string path = write_dc_wav("preview_stop.wav", kLongFrames, kLevelA);

    ASSERT_EQ(phairdj_engine_start_preview(engine, path.c_str()), PhairdjResult_Ok);

    std::vector<float> cue(256 * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_cue_block(engine, cue.data(), 256),
              PhairdjResult_Ok);
    ASSERT_GT(peak_of(cue), 0.1f);

    phairdj_engine_stop_preview(engine);
    EXPECT_EQ(phairdj_engine_is_previewing(engine), 0);

    std::fill(cue.begin(), cue.end(), 0.0f);
    ASSERT_EQ(phairdj_engine_render_cue_block(engine, cue.data(), 256),
              PhairdjResult_Ok);
    EXPECT_FLOAT_EQ(peak_of(cue), 0.0f);

    phairdj_engine_destroy(engine);
}

TEST(PreviewCApiTest, ANewPreviewReplacesTheRunningOne) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    const std::string first = write_dc_wav("preview_first.wav", kLongFrames, kLevelA);
    const std::string second = write_dc_wav("preview_second.wav", kLongFrames, kLevelB);

    ASSERT_EQ(phairdj_engine_start_preview(engine, first.c_str()), PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_start_preview(engine, second.c_str()), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_is_previewing(engine), 1);

    // The second track plays — the level of the first one is gone.
    std::vector<float> cue(256 * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_cue_block(engine, cue.data(), 256),
              PhairdjResult_Ok);
    const float peak = peak_of(cue);
    EXPECT_GT(peak, kLevelA);
    EXPECT_NEAR(peak, kLevelB * 0.8f, 0.05f);

    phairdj_engine_destroy(engine);
}

TEST(PreviewCApiTest, AnInvalidPathIsReportedWithoutACrash) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    EXPECT_EQ(phairdj_engine_start_preview(engine, nullptr), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_start_preview(engine,
                                            (test_directory() / "missing.wav").string().c_str()),
              PhairdjResult_Io);
    EXPECT_EQ(phairdj_engine_is_previewing(engine), 0);

    // The cue bus stays silent after the failed start.
    std::vector<float> cue(256 * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_cue_block(engine, cue.data(), 256),
              PhairdjResult_Ok);
    EXPECT_FLOAT_EQ(peak_of(cue), 0.0f);

    phairdj_engine_destroy(engine);
}

TEST(PreviewCApiTest, ANullHandleIsRefused) {
    EXPECT_EQ(phairdj_engine_start_preview(nullptr, "/tmp/whatever.wav"),
              PhairdjResult_InvalidArg);
    phairdj_engine_stop_preview(nullptr);
    EXPECT_EQ(phairdj_engine_is_previewing(nullptr), 0);
}
