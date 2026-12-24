// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * xfader_curve_test.cpp — Tests for the selectable crossfader curves.
 *
 * Covered requirements:
 *   MIXER-003  crossfader (equal-power, linear and ScratchCut curve)
 *
 * The curves are described with the crossfader position in the -1 … +1
 * notation: -1 is Deck A, 0 the centre, +1 is Deck B.  The engine takes the
 * position in the 0.0 … 1.0 notation, so the tests convert the two.
 *
 * The tests do not need an audio device: the mixer renders offline and the
 * deck-level tests drive the deck chain directly.
 */

#include "phairdj_engine.h"

#include "deck.hpp"
#include "engine_defaults.hpp"
#include "mixer.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <string>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/** Frames of the test signal (2 s at 44.1 kHz). */
constexpr uint32_t kTestFrames = 2 * kSampleRate;

/** Level of the test signal; small enough to stay below the limiter. */
constexpr float kDcLevel = 0.25f;

/** Frames rendered to let the ramps settle before a measurement. */
constexpr uint32_t kSettleFrames = 4096;

/** Frames of the block that is measured. */
constexpr uint32_t kMeasureFrames = 512;

/**
 * Ramp time used by the tests.
 *
 * The shortest ramp the mixer accepts makes the parameter ramps settle
 * within a few hundred frames, so a measurement does not depend on how long
 * the test waits.
 */
constexpr double kTestSmoothingMs = 0.1;

/** A crossfader position in the -1 … +1 notation. */
constexpr float kPositions[] = {-1.0f, -0.85f, 0.0f, 0.85f, 1.0f};

/** Convert a position in the -1 … +1 notation into the engine notation. */
float to_engine_position(float xfader) {
    return (xfader + 1.0f) * 0.5f;
}

/** The smoothstep curve of the ScratchCut curve (0.0 … 1.0). */
float smoothstep01(float x) {
    if (x <= 0.0f) return 0.0f;
    if (x >= 1.0f) return 1.0f;
    return x * x * (3.0f - 2.0f * x);
}

/** The gain of Deck A of the ScratchCut curve at a position. */
float scratch_gain_a(float xfader) {
    const float t = to_engine_position(xfader);
    const float edge = 1.0f - phairdj::defaults::CROSSFADER_SCRATCH_CUT_WIDTH;
    if (t <= edge) return 1.0f;
    return 1.0f - smoothstep01((t - edge) / phairdj::defaults::CROSSFADER_SCRATCH_CUT_WIDTH);
}

/** The gain of Deck B of the ScratchCut curve at a position. */
float scratch_gain_b(float xfader) {
    const float t = to_engine_position(xfader);
    const float edge = phairdj::defaults::CROSSFADER_SCRATCH_CUT_WIDTH;
    if (t >= edge) return 1.0f;
    return smoothstep01(t / edge);
}

/** The gain of Deck A of a curve at a position. */
float expected_gain_a(PhairdjCrossfaderCurve curve, float xfader) {
    const float t = to_engine_position(xfader);
    switch (curve) {
        case PhairdjCrossfaderCurve_Linear:
            return 1.0f - t;
        case PhairdjCrossfaderCurve_ScratchCut:
            return scratch_gain_a(xfader);
        case PhairdjCrossfaderCurve_ConstantPower:
        default:
            return std::cos(t * 1.5707963267948966f);
    }
}

/** The gain of Deck B of a curve at a position. */
float expected_gain_b(PhairdjCrossfaderCurve curve, float xfader) {
    const float t = to_engine_position(xfader);
    switch (curve) {
        case PhairdjCrossfaderCurve_Linear:
            return t;
        case PhairdjCrossfaderCurve_ScratchCut:
            return scratch_gain_b(xfader);
        case PhairdjCrossfaderCurve_ConstantPower:
        default:
            return std::sin(t * 1.5707963267948966f);
    }
}

std::filesystem::path test_directory() {
    static const std::filesystem::path dir = [] {
        std::filesystem::path p =
            std::filesystem::temp_directory_path() / "phairdj_native_tests";
        std::filesystem::create_directories(p);
        return p;
    }();
    return dir;
}

// ---------------------------------------------------------------------------
// WAV writer — 16 bit PCM, interleaved stereo
// ---------------------------------------------------------------------------

void write_u16(std::ofstream& out, uint16_t value) {
    out.write(reinterpret_cast<const char*>(&value), sizeof(value));
}

void write_u32(std::ofstream& out, uint32_t value) {
    out.write(reinterpret_cast<const char*>(&value), sizeof(value));
}

/** Write a constant stereo signal to a 16 bit WAV file. */
std::string write_dc_wav(const std::string& name, float level) {
    const std::filesystem::path path = test_directory() / name;
    std::ofstream out(path, std::ios::binary);
    if (!out) return {};

    const uint32_t data_bytes = kTestFrames * 2 * static_cast<uint32_t>(sizeof(int16_t));

    out.write("RIFF", 4);
    write_u32(out, 36u + data_bytes);
    out.write("WAVE", 4);
    out.write("fmt ", 4);
    write_u32(out, 16u);
    write_u16(out, 1u);                        // PCM
    write_u16(out, 2u);                        // channels
    write_u32(out, kSampleRate);
    write_u32(out, kSampleRate * 2u * 2u);     // byte rate
    write_u16(out, 4u);                        // block align
    write_u16(out, 16u);                       // bits per sample
    out.write("data", 4);
    write_u32(out, data_bytes);

    const auto sample = static_cast<int16_t>(std::lround(level * 32767.0f));
    for (uint32_t frame = 0; frame < kTestFrames; ++frame) {
        write_u16(out, static_cast<uint16_t>(sample));
        write_u16(out, static_cast<uint16_t>(sample));
    }
    out.close();
    return path.string();
}

/** A deck that plays the given file and is ready to be rendered. */
phairdj::Deck* make_playing_deck(phairdj::Deck& deck, const std::string& path) {
    EXPECT_TRUE(deck.load(path, kSampleRate));
    deck.play();
    EXPECT_TRUE(deck.wait_until_buffered(kTestFrames, 5000));
    return &deck;
}

// ---------------------------------------------------------------------------
// Measurement
// ---------------------------------------------------------------------------

/**
 * The level of the master output of a mixer that carries one deck.
 *
 * The mixer is set to the given curve and position, the ramps are allowed to
 * settle and the level of the block behind them is returned.  The deck plays
 * a constant signal, so the level is the gain of the crossfader.
 */
float measure_gain(phairdj::Mixer& mixer, PhairdjCrossfaderCurve curve, float xfader) {
    mixer.set_crossfader_curve(curve);
    mixer.set_crossfader(to_engine_position(xfader));

    // Let the ramp of the crossfader settle.
    std::vector<float> settle(kSettleFrames * 2, 0.0f);
    mixer.process_block(settle.data(), kSettleFrames);

    // Measure the block behind the settled ramp.
    std::vector<float> block(kMeasureFrames * 2, 0.0f);
    mixer.process_block(block.data(), kMeasureFrames);

    float level = 0.0f;
    for (float sample : block) {
        level = std::max(level, std::fabs(sample));
    }
    return level / kDcLevel;
}

/** Create an engine for the C ABI tests. */
PhairdjEngine* make_engine() {
    PhairdjEngineConfig cfg{kSampleRate, 128, 2};
    return phairdj_engine_create(&cfg);
}

} // namespace

// ---------------------------------------------------------------------------
// The curves
// ---------------------------------------------------------------------------

TEST(CrossfaderCurve, EveryCurveShapesTheDeckGains) {
    const std::string path = write_dc_wav("xfader_curve.wav", kDcLevel);

    static phairdj::Deck deck_a;
    static phairdj::Deck deck_b;
    make_playing_deck(deck_a, path);
    make_playing_deck(deck_b, path);

    // The two mixers carry one deck each, so the gain of a deck can be
    // measured on its own.
    std::array<phairdj::Deck*, 2> decks_a = {&deck_a, nullptr};
    std::array<phairdj::Deck*, 2> decks_b = {nullptr, &deck_b};
    phairdj::Mixer mixer_a(decks_a);
    phairdj::Mixer mixer_b(decks_b);
    mixer_a.configure(kSampleRate, kTestSmoothingMs);
    mixer_b.configure(kSampleRate, kTestSmoothingMs);

    const PhairdjCrossfaderCurve curves[] = {
        PhairdjCrossfaderCurve_ConstantPower,
        PhairdjCrossfaderCurve_Linear,
        PhairdjCrossfaderCurve_ScratchCut,
    };

    for (PhairdjCrossfaderCurve curve : curves) {
        for (float xfader : kPositions) {
            const float gain_a = measure_gain(mixer_a, curve, xfader);
            const float gain_b = measure_gain(mixer_b, curve, xfader);

            EXPECT_NEAR(gain_a, expected_gain_a(curve, xfader), 0.02f)
                << "curve " << static_cast<int>(curve) << " at " << xfader;
            EXPECT_NEAR(gain_b, expected_gain_b(curve, xfader), 0.02f)
                << "curve " << static_cast<int>(curve) << " at " << xfader;
        }
    }
}

TEST(CrossfaderCurve, TheConstantPowerCurveKeepsTheVolumeConstant) {
    const std::string path = write_dc_wav("xfader_constant_power.wav", kDcLevel);

    static phairdj::Deck deck_a;
    make_playing_deck(deck_a, path);

    std::array<phairdj::Deck*, 2> decks = {&deck_a, nullptr};
    phairdj::Mixer mixer(decks);
    mixer.configure(kSampleRate, kTestSmoothingMs);

    // In the centre of the travel both decks carry the same gain; the sum of
    // the two gains stays at the level of one deck.
    const float centre = measure_gain(mixer, PhairdjCrossfaderCurve_ConstantPower, 0.0f);
    EXPECT_NEAR(centre, 0.7071f, 0.02f);
}

TEST(CrossfaderCurve, TheLinearCurveBlendsStraight) {
    const std::string path = write_dc_wav("xfader_linear.wav", kDcLevel);

    static phairdj::Deck deck_a;
    make_playing_deck(deck_a, path);

    std::array<phairdj::Deck*, 2> decks = {&deck_a, nullptr};
    phairdj::Mixer mixer(decks);
    mixer.configure(kSampleRate, kTestSmoothingMs);

    EXPECT_NEAR(
        measure_gain(mixer, PhairdjCrossfaderCurve_Linear, 0.0f), 0.5f, 0.02f);
    EXPECT_NEAR(
        measure_gain(mixer, PhairdjCrossfaderCurve_Linear, -0.85f), 0.925f, 0.02f);
    EXPECT_NEAR(
        measure_gain(mixer, PhairdjCrossfaderCurve_Linear, 0.85f), 0.075f, 0.02f);
}

TEST(CrossfaderCurve, TheScratchCutCurveCutsInTheOuterRegion) {
    const std::string path = write_dc_wav("xfader_scratch_cut.wav", kDcLevel);

    static phairdj::Deck deck_a;
    make_playing_deck(deck_a, path);

    std::array<phairdj::Deck*, 2> decks = {&deck_a, nullptr};
    phairdj::Mixer mixer(decks);
    mixer.configure(kSampleRate, kTestSmoothingMs);

    // Deck A stays at unity until the crossfader is pushed to the right; the
    // cut then happens in the outer region.
    EXPECT_NEAR(
        measure_gain(mixer, PhairdjCrossfaderCurve_ScratchCut, 0.0f), 1.0f, 0.02f);
    EXPECT_NEAR(
        measure_gain(mixer, PhairdjCrossfaderCurve_ScratchCut, -0.85f), 1.0f, 0.02f);
    EXPECT_NEAR(
        measure_gain(mixer, PhairdjCrossfaderCurve_ScratchCut, 0.85f),
        scratch_gain_a(0.85f), 0.02f);
    EXPECT_NEAR(
        measure_gain(mixer, PhairdjCrossfaderCurve_ScratchCut, 1.0f), 0.0f, 0.02f);
}

// ---------------------------------------------------------------------------
// The C ABI
// ---------------------------------------------------------------------------

TEST(CrossfaderCurve, TheCAbiReadsBackEveryCurve) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    // The engine starts with the equal-power curve.
    EXPECT_EQ(phairdj_engine_get_crossfader_curve(engine),
              PhairdjCrossfaderCurve_ConstantPower);

    phairdj_engine_set_crossfader_curve(engine, PhairdjCrossfaderCurve_Linear);
    EXPECT_EQ(phairdj_engine_get_crossfader_curve(engine),
              PhairdjCrossfaderCurve_Linear);

    phairdj_engine_set_crossfader_curve(engine, PhairdjCrossfaderCurve_ScratchCut);
    EXPECT_EQ(phairdj_engine_get_crossfader_curve(engine),
              PhairdjCrossfaderCurve_ScratchCut);

    phairdj_engine_set_crossfader_curve(engine, PhairdjCrossfaderCurve_ConstantPower);
    EXPECT_EQ(phairdj_engine_get_crossfader_curve(engine),
              PhairdjCrossfaderCurve_ConstantPower);

    phairdj_engine_destroy(engine);
}

TEST(CrossfaderCurve, TheCAbiIgnoresAnUnknownCurve) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    phairdj_engine_set_crossfader_curve(engine, PhairdjCrossfaderCurve_ScratchCut);

    // A value the engine does not know leaves the curve in place.
    phairdj_engine_set_crossfader_curve(engine, static_cast<PhairdjCrossfaderCurve>(99));
    EXPECT_EQ(phairdj_engine_get_crossfader_curve(engine),
              PhairdjCrossfaderCurve_ScratchCut);

    phairdj_engine_set_crossfader_curve(engine, static_cast<PhairdjCrossfaderCurve>(-1));
    EXPECT_EQ(phairdj_engine_get_crossfader_curve(engine),
              PhairdjCrossfaderCurve_ScratchCut);

    phairdj_engine_destroy(engine);
}

TEST(CrossfaderCurve, TheCAbiSurvivesANullEngine) {
    // A null handle must not crash; the neutral values are returned instead.
    phairdj_engine_set_crossfader_curve(nullptr, PhairdjCrossfaderCurve_Linear);
    EXPECT_EQ(phairdj_engine_get_crossfader_curve(nullptr),
              PhairdjCrossfaderCurve_ConstantPower);
}
