// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * cue_bus_test.cpp — Tests for the cue bus of the native engine.
 *
 * Covered requirement:
 *   AUDIO-009  cue output: selectable cue source per deck, cue blend and
 *              cue gain, independent of the channel fader.
 *
 * The tests need no audio device: the decks are rendered offline through
 * the mixer, and the deck-level tests drive the deck chain directly.
 */

#include "phairdj_engine.h"

#include "deck.hpp"
#include "deck_chain.hpp"
#include "engine_defaults.hpp"
#include "mixer.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <memory>
#include <string>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/** Frames of the test signal (1 s at 44.1 kHz). */
constexpr uint32_t kTestFrames = 44100;

/**
 * Frames the ramps need to settle.
 *
 * The parameter ramps are one-pole filters with a 10 ms time constant, so
 * the residual after N frames is exp(-N / (0.01 * rate)).  8192 frames
 * bring the residual below 1e-8.
 */
constexpr uint32_t kSettleFrames = 8192;

/** Frames of the measured block. */
constexpr uint32_t kBlockFrames = 1024;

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

/**
 * Write a 16 bit stereo WAV file that holds a constant level.
 *
 * A constant signal keeps the measurement independent of the filter state,
 * so the expectations stay readable.
 */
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
    write_u16(out, 1u);
    write_u16(out, 2u);
    write_u32(out, kSampleRate);
    write_u32(out, kSampleRate * 2u * 2u);
    write_u16(out, 4u);
    write_u16(out, 16u);
    out.write("data", 4);
    write_u32(out, data_bytes);

    const auto sample = static_cast<int16_t>(
        std::lround(std::clamp(level, -1.0f, 1.0f) * 32767.0f));
    for (uint32_t frame = 0; frame < kTestFrames; ++frame) {
        write_u16(out, static_cast<uint16_t>(sample));
        write_u16(out, static_cast<uint16_t>(sample));
    }
    out.close();
    return path.string();
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/** A deck that plays the given file and is ready to be rendered. */
phairdj::Deck* make_playing_deck(phairdj::Deck& deck, const std::string& path) {
    EXPECT_TRUE(deck.load(path, kSampleRate));
    deck.play();
    EXPECT_TRUE(deck.wait_until_buffered(kTestFrames, 5000));
    return &deck;
}

/** A mixer that sums the given decks. */
std::unique_ptr<phairdj::Mixer> make_mixer(phairdj::Deck* deck_a, phairdj::Deck* deck_b) {
    auto mixer = std::make_unique<phairdj::Mixer>(
        std::array<phairdj::Deck*, 2>{deck_a, deck_b});
    mixer->configure(kSampleRate, phairdj::defaults::SMOOTHING_MS);
    return mixer;
}

/** Frames the mixer processes per call. */
constexpr uint32_t kMaxBlock = 4096;

/** Render `frames` frames of the master signal. */
std::vector<float> render_master(phairdj::Mixer& mixer, uint32_t frames) {
    std::vector<float> block(frames * 2, 0.0f);
    uint32_t done = 0;
    while (done < frames) {
        const uint32_t chunk = std::min(kMaxBlock, frames - done);
        mixer.process_block(block.data() + static_cast<std::ptrdiff_t>(done) * 2, chunk);
        done += chunk;
    }
    return block;
}

/** Render `frames` frames of the cue bus. */
std::vector<float> render_cue(phairdj::Mixer& mixer, uint32_t frames) {
    std::vector<float> block(frames * 2, 0.0f);
    uint32_t done = 0;
    while (done < frames) {
        const uint32_t chunk = std::min(kMaxBlock, frames - done);
        mixer.process_cue_block(block.data() + static_cast<std::ptrdiff_t>(done) * 2, chunk);
        done += chunk;
    }
    return block;
}

/** The level of the left channel of a rendered block. */
double level_left(const std::vector<float>& block) {
    return std::fabs(static_cast<double>(block[0]));
}

/** Create an engine for the C ABI tests. */
PhairdjEngine* make_engine() {
    PhairdjEngineConfig cfg{kSampleRate, 128, 2};
    return phairdj_engine_create(&cfg);
}

} // namespace

// ---------------------------------------------------------------------------
// Cue source per deck
// ---------------------------------------------------------------------------

TEST(CueBus, CuedDeckWithClosedFaderIsSilentOnTheMasterAndAudibleOnTheCueBus) {
    const std::string path = write_dc_wav("cue_bus_dc.wav", 0.5f);

    static phairdj::Deck deck_a;
    make_playing_deck(deck_a, path);

    auto mixer = make_mixer(&deck_a, nullptr);
    mixer->set_crossfader(0.0f);
    mixer->set_deck_cue(0, true);
    EXPECT_TRUE(mixer->is_deck_cue(0));
    EXPECT_FALSE(mixer->is_deck_cue(1));

    // Close the channel fader: the deck disappears from the master output.
    deck_a.set_gain(0.0f);

    // Let the ramps settle.
    render_master(*mixer, kSettleFrames);

    const std::vector<float> master = render_master(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(master), 0.0, 1e-6);

    // The cue bus still carries the deck, because the tap is taken before
    // the channel fader.
    const std::vector<float> cue = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(cue),
                0.5 * phairdj::defaults::CUE_GAIN_DEFAULT, 0.02);
}

TEST(CueBus, DecksThatAreNotCuedStayOffTheCueBus) {
    const std::string path = write_dc_wav("cue_bus_two_decks.wav", 0.5f);

    static phairdj::Deck deck_a;
    static phairdj::Deck deck_b;
    make_playing_deck(deck_a, path);
    make_playing_deck(deck_b, path);

    auto mixer = make_mixer(&deck_a, &deck_b);
    mixer->set_crossfader(0.5f);
    mixer->set_cue_mix(0.0f);
    mixer->set_cue_gain(1.0f);

    // Only Deck A is cued.
    mixer->set_deck_cue(0, true);
    mixer->set_deck_cue(1, false);

    render_master(*mixer, kSettleFrames);
    const std::vector<float> cue = render_cue(*mixer, kBlockFrames);

    // The cue bus carries one deck, not the sum of both.
    EXPECT_NEAR(level_left(cue), 0.5, 0.02);
}

TEST(CueBus, AnInvalidDeckIndexIsIgnored) {
    auto mixer = make_mixer(nullptr, nullptr);
    mixer->set_deck_cue(7, true);
    EXPECT_FALSE(mixer->is_deck_cue(7));
    EXPECT_FALSE(mixer->is_deck_cue(-1));
}

// ---------------------------------------------------------------------------
// Cue blend and cue gain
// ---------------------------------------------------------------------------

TEST(CueBus, CueMixAtOneOutputsTheMasterSignal) {
    const std::string path = write_dc_wav("cue_bus_mix.wav", 0.5f);

    static phairdj::Deck deck_a;
    make_playing_deck(deck_a, path);

    auto mixer = make_mixer(&deck_a, nullptr);
    mixer->set_crossfader(0.0f);
    mixer->set_deck_cue(0, true);
    mixer->set_cue_mix(1.0f);
    mixer->set_cue_gain(1.0f);

    render_master(*mixer, kSettleFrames);

    const std::vector<float> master = render_master(*mixer, kBlockFrames);
    ASSERT_GT(level_left(master), 0.1);

    const std::vector<float> cue = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(cue), level_left(master), 0.02);
}

TEST(CueBus, CueMixAtZeroOutputsTheCueSignalOnly) {
    const std::string path = write_dc_wav("cue_bus_cue_only.wav", 0.5f);

    static phairdj::Deck deck_a;
    make_playing_deck(deck_a, path);

    auto mixer = make_mixer(&deck_a, nullptr);
    mixer->set_crossfader(0.0f);
    mixer->set_deck_cue(0, true);
    mixer->set_cue_mix(0.0f);
    mixer->set_cue_gain(1.0f);

    // Close the fader: the master is silent, the cue signal is not.
    deck_a.set_gain(0.0f);
    render_master(*mixer, kSettleFrames);

    const std::vector<float> master = render_master(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(master), 0.0, 1e-6);

    const std::vector<float> cue = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(cue), 0.5, 0.02);
}

TEST(CueBus, CueGainScalesTheCueBus) {
    const std::string path = write_dc_wav("cue_bus_gain.wav", 0.5f);

    static phairdj::Deck deck_a;
    make_playing_deck(deck_a, path);

    auto mixer = make_mixer(&deck_a, nullptr);
    mixer->set_crossfader(0.0f);
    mixer->set_deck_cue(0, true);
    mixer->set_cue_mix(0.0f);
    mixer->set_cue_gain(1.0f);

    render_master(*mixer, kSettleFrames);
    const std::vector<float> loud = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(loud), 0.5, 0.02);

    // Half the gain halves the cue bus.
    mixer->set_cue_gain(0.5f);
    render_master(*mixer, kSettleFrames);
    const std::vector<float> quiet = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(quiet), 0.25, 0.02);
}

// ---------------------------------------------------------------------------
// C ABI
// ---------------------------------------------------------------------------

TEST(CueBus, TheAbiExposesTheCueBus) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    EXPECT_EQ(phairdj_engine_is_deck_cue(engine, 0), 0);
    phairdj_engine_set_deck_cue(engine, 0, 1);
    EXPECT_EQ(phairdj_engine_is_deck_cue(engine, 0), 1);
    phairdj_engine_set_deck_cue(engine, 0, 0);
    EXPECT_EQ(phairdj_engine_is_deck_cue(engine, 0), 0);

    phairdj_engine_set_cue_mix(engine, 0.5f);
    phairdj_engine_set_cue_gain(engine, 0.5f);

    std::vector<float> block(kBlockFrames * 2, 0.0f);
    EXPECT_EQ(phairdj_engine_render_cue_block(engine, block.data(), kBlockFrames),
              PhairdjResult_Ok);
    for (float sample : block) {
        EXPECT_TRUE(std::isfinite(sample));
        EXPECT_EQ(sample, 0.0f);
    }

    phairdj_engine_destroy(engine);
}

TEST(CueBus, TheAbiRefusesInvalidArguments) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    // An invalid deck index is ignored.
    phairdj_engine_set_deck_cue(engine, 9, 1);
    EXPECT_EQ(phairdj_engine_is_deck_cue(engine, 9), 0);

    std::vector<float> block(kBlockFrames * 2, 0.0f);
    EXPECT_EQ(phairdj_engine_render_cue_block(engine, nullptr, kBlockFrames),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_render_cue_block(engine, block.data(), 0),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_render_cue_block(engine, block.data(),
                                               PHAIRDJ_MAX_RENDER_FRAMES + 1u),
              PhairdjResult_InvalidArg);

    phairdj_engine_destroy(engine);
}

TEST(CueBus, TheAbiHandlesANullEngine) {
    float sample = 0.0f;

    phairdj_engine_set_deck_cue(nullptr, 0, 1);
    EXPECT_EQ(phairdj_engine_is_deck_cue(nullptr, 0), 0);
    phairdj_engine_set_cue_mix(nullptr, 0.5f);
    phairdj_engine_set_cue_gain(nullptr, 0.5f);
    EXPECT_EQ(phairdj_engine_render_cue_block(nullptr, &sample, 1),
              PhairdjResult_InvalidArg);
}
