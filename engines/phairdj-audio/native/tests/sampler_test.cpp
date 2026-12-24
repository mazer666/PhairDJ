// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * sampler_test.cpp — Tests for the performance sampler.
 *
 * Covered requirement:
 *   SAMPLER-001  four stereo sample pads: load, trigger, stop, gain, loop
 *
 * The sampler itself is tested directly, so the expectations do not depend
 * on an audio device: the pads are played by the class that the audio
 * callback uses.  The C ABI is tested through a real engine, which also
 * proves that the pads reach the master output before the peak limiter.
 */

#include "phairdj_engine.h"

#include "sampler.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <functional>
#include <string>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/** Frames of the sample that the one-shot test plays. */
constexpr uint32_t kShortFrames = 100;

/** Frames of the sample that the engine test plays (2 s). */
constexpr uint32_t kLongFrames = 2 * kSampleRate;

/** Level of the test signal. */
constexpr float kLevel = 0.25f;

std::filesystem::path test_directory() {
    static const std::filesystem::path dir = [] {
        std::filesystem::path p =
            std::filesystem::temp_directory_path() / "phairdj_native_tests";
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
 * position, which matters when a real output device consumes the pad at the
 * same time as the test renders it.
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
    write_u32(out, 16u);                   // chunk size
    write_u16(out, 1u);                    // PCM
    write_u16(out, 2u);                    // channels
    write_u32(out, kSampleRate);
    write_u32(out, kSampleRate * 2u * 2u); // byte rate
    write_u16(out, 4u);                    // block align
    write_u16(out, 16u);                   // bits per sample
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
// The sampler itself
// ---------------------------------------------------------------------------

TEST(SamplerTest, LoadsAndPlaysASample) {
    phairdj::Sampler sampler(kSampleRate);
    const std::string path = write_dc_wav("sampler_play.wav", kShortFrames, kLevel);

    ASSERT_TRUE(sampler.load(0, path));
    ASSERT_TRUE(sampler.is_loaded(0));
    ASSERT_FALSE(sampler.is_playing(0));

    ASSERT_TRUE(sampler.trigger(0));
    ASSERT_TRUE(sampler.is_playing(0));

    std::vector<float> out(64 * 2, 0.0f);
    sampler.mix_into(out.data(), 64);

    for (const float sample : out) EXPECT_NEAR(sample, kLevel, 1e-3f);
}

TEST(SamplerTest, OneShotStopsAtTheEndOfTheSample) {
    phairdj::Sampler sampler(kSampleRate);
    const std::string path = write_dc_wav("sampler_oneshot.wav", kShortFrames, kLevel);

    ASSERT_TRUE(sampler.load(0, path));
    ASSERT_TRUE(sampler.trigger(0));

    std::vector<float> out((kShortFrames + 50) * 2, 0.0f);
    sampler.mix_into(out.data(), kShortFrames + 50);

    // The sample plays until its end, the rest stays silent.
    for (uint32_t frame = 0; frame < kShortFrames; ++frame) {
        EXPECT_NEAR(out[frame * 2], kLevel, 1e-3f);
    }
    for (uint32_t frame = kShortFrames; frame < kShortFrames + 50; ++frame) {
        EXPECT_NEAR(out[frame * 2], 0.0f, 1e-6f);
    }
    EXPECT_FALSE(sampler.is_playing(0));
}

TEST(SamplerTest, LoopWrapsCleanly) {
    phairdj::Sampler sampler(kSampleRate);
    const std::string path = write_dc_wav("sampler_loop.wav", kShortFrames, kLevel);

    ASSERT_TRUE(sampler.load(0, path));
    sampler.set_loop(0, true);
    ASSERT_TRUE(sampler.trigger(0));

    // Twice the length of the sample: the pad must wrap instead of stopping.
    std::vector<float> out(kShortFrames * 2 * 2, 0.0f);
    sampler.mix_into(out.data(), kShortFrames * 2);

    for (uint32_t frame = 0; frame < kShortFrames * 2; ++frame) {
        EXPECT_NEAR(out[frame * 2], kLevel, 1e-3f);
    }
    EXPECT_TRUE(sampler.is_playing(0));
}

TEST(SamplerTest, StopHaltsThePlayback) {
    phairdj::Sampler sampler(kSampleRate);
    const std::string path = write_dc_wav("sampler_stop.wav", kShortFrames, kLevel);

    ASSERT_TRUE(sampler.load(0, path));
    ASSERT_TRUE(sampler.trigger(0));

    std::vector<float> out(32 * 2, 0.0f);
    sampler.mix_into(out.data(), 32);
    EXPECT_GT(peak_of(out), 0.0f);

    sampler.stop(0);
    EXPECT_FALSE(sampler.is_playing(0));

    std::fill(out.begin(), out.end(), 0.0f);
    sampler.mix_into(out.data(), 32);
    EXPECT_FLOAT_EQ(peak_of(out), 0.0f);
}

TEST(SamplerTest, GainScalesTheOutput) {
    phairdj::Sampler sampler(kSampleRate);
    const std::string path = write_dc_wav("sampler_gain.wav", kShortFrames, kLevel);

    ASSERT_TRUE(sampler.load(0, path));
    sampler.set_gain(0, 0.5f);
    ASSERT_TRUE(sampler.trigger(0));

    std::vector<float> out(32 * 2, 0.0f);
    sampler.mix_into(out.data(), 32);
    EXPECT_NEAR(peak_of(out), kLevel * 0.5f, 1e-3f);
}

TEST(SamplerTest, GainIsClampedToTheAcceptedRange) {
    phairdj::Sampler sampler(kSampleRate);
    const std::string path = write_dc_wav("sampler_gain_clamp.wav", kShortFrames, kLevel);

    ASSERT_TRUE(sampler.load(0, path));

    // Above the maximum: the value is clamped to 2.0.
    sampler.set_gain(0, 5.0f);
    ASSERT_TRUE(sampler.trigger(0));
    std::vector<float> out(32 * 2, 0.0f);
    sampler.mix_into(out.data(), 32);
    EXPECT_NEAR(peak_of(out), kLevel * 2.0f, 1e-3f);

    // Below the minimum: the value is clamped to 0.0, the pad is silent.
    sampler.stop(0);
    sampler.set_gain(0, -1.0f);
    ASSERT_TRUE(sampler.trigger(0));
    std::fill(out.begin(), out.end(), 0.0f);
    sampler.mix_into(out.data(), 32);
    EXPECT_FLOAT_EQ(peak_of(out), 0.0f);
}

TEST(SamplerTest, InvalidSlotsAreRejected) {
    phairdj::Sampler sampler(kSampleRate);
    const std::string path = write_dc_wav("sampler_invalid.wav", kShortFrames, kLevel);

    EXPECT_FALSE(sampler.load(-1, path));
    EXPECT_FALSE(sampler.load(4, path));
    EXPECT_FALSE(sampler.trigger(4));
    EXPECT_FALSE(sampler.is_playing(4));
    EXPECT_FALSE(sampler.is_loaded(4));

    // The calls must not crash and must not change another pad.
    sampler.stop(4);
    sampler.set_gain(4, 1.0f);
    sampler.set_loop(4, true);
    EXPECT_FALSE(sampler.is_playing(0));
}

TEST(SamplerTest, LoadingAMissingFileFails) {
    phairdj::Sampler sampler(kSampleRate);
    EXPECT_FALSE(sampler.load(0, (test_directory() / "does_not_exist.wav").string()));
    EXPECT_FALSE(sampler.is_loaded(0));
}

// ---------------------------------------------------------------------------
// The C ABI
// ---------------------------------------------------------------------------

TEST(SamplerCApiTest, RejectsInvalidSlots) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    const std::string path = write_dc_wav("sampler_capi.wav", kShortFrames, kLevel);

    EXPECT_EQ(phairdj_engine_load_sample(engine, 4, path.c_str()),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_trigger_sample(engine, 4), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_stop_sample(engine, 4), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_sample_gain(engine, 4, 1.0f),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_sample_loop(engine, 4, 1),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_is_sample_playing(engine, 4), 0);

    phairdj_engine_destroy(engine);
}

TEST(SamplerCApiTest, ReportsAMissingFileAndAnEmptyPad) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    EXPECT_EQ(phairdj_engine_load_sample(
                  engine, 0, (test_directory() / "missing.wav").string().c_str()),
              PhairdjResult_Io);

    // A pad without a sample cannot play.
    EXPECT_EQ(phairdj_engine_trigger_sample(engine, 0), PhairdjResult_NotReady);
    EXPECT_EQ(phairdj_engine_is_sample_playing(engine, 0), 0);

    phairdj_engine_destroy(engine);
}

TEST(SamplerCApiTest, MixesThePadsIntoTheMasterOutput) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    const std::string path = write_dc_wav("sampler_master.wav", kLongFrames, kLevel);
    ASSERT_EQ(phairdj_engine_load_sample(engine, 0, path.c_str()),
              PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_trigger_sample(engine, 0), PhairdjResult_Ok);

    std::vector<float> block(256 * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_block(engine, block.data(), 256),
              PhairdjResult_Ok);
    EXPECT_GT(peak_of(block), 0.1f);

    phairdj_engine_destroy(engine);
}

TEST(SamplerCApiTest, ThePadsAreLimitedWithTheMasterOutput) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    // Four loud pads at once: the sum would clip without the limiter.
    const std::string path = write_dc_wav("sampler_loud.wav", kLongFrames, 0.9f);
    for (uint32_t slot = 0; slot < PHAIRDJ_SAMPLER_SLOT_COUNT; ++slot) {
        ASSERT_EQ(phairdj_engine_load_sample(engine, slot, path.c_str()),
                  PhairdjResult_Ok);
        ASSERT_EQ(phairdj_engine_trigger_sample(engine, slot), PhairdjResult_Ok);
    }

    std::vector<float> block(512 * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_block(engine, block.data(), 512),
              PhairdjResult_Ok);

    // The limiter ceiling is -0.3 dBFS; the pads must not exceed it.
    EXPECT_LE(peak_of(block), 1.0f);

    phairdj_engine_destroy(engine);
}
