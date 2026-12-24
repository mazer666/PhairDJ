// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * trim_test.cpp — Tests for the channel trim of the native engine.
 *
 * Covered behaviour:
 *   - the channel trim scales the deck output
 *   - the channel trim is part of the pre-fader tap, so the cue bus of a
 *     cued deck carries it (AUDIO-009)
 *   - the channel trim is clamped to the accepted range
 *   - a change of the channel trim is ramped, so it does not click
 *     (MIXER-006)
 *   - the C ABI exposes the channel trim
 *
 * The tests need no audio device: the deck chain is driven directly and the
 * mixer renders the master signal and the cue bus offline.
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

/** Frames the mixer processes per call. */
constexpr uint32_t kMaxBlock = 4096;

/** Frames of the measured block. */
constexpr uint32_t kBlockFrames = 1024;

/** Level of the constant test signal. */
constexpr float kSignalLevel = 0.5f;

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

/** Render `frames` frames of one deck. */
std::vector<float> render_deck(phairdj::Deck& deck, uint32_t frames) {
    std::vector<float> block(frames * 2, 0.0f);
    uint32_t done = 0;
    while (done < frames) {
        const uint32_t chunk = std::min(kMaxBlock, frames - done);
        deck.mix_into(block.data() + static_cast<std::ptrdiff_t>(done) * 2, chunk);
        done += chunk;
    }
    return block;
}

/** A mixer that sums the given decks. */
std::unique_ptr<phairdj::Mixer> make_mixer(phairdj::Deck* deck_a, phairdj::Deck* deck_b) {
    auto mixer = std::make_unique<phairdj::Mixer>(
        std::array<phairdj::Deck*, 2>{deck_a, deck_b});
    mixer->configure(kSampleRate, phairdj::defaults::SMOOTHING_MS);
    return mixer;
}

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

/**
 * The level of the left channel at a given frame.
 *
 * The parameter ramps need a moment to settle, so a measurement must not
 * read the first frame of a block.
 */
double level_left_at(const std::vector<float>& block, uint32_t frame) {
    return std::fabs(static_cast<double>(block[frame * 2]));
}

/** Largest difference between two consecutive samples of the left channel. */
double max_step(const std::vector<float>& buffer, uint32_t start_frame, uint32_t frames) {
    double largest = 0.0;
    for (uint32_t i = 1; i < frames; ++i) {
        const double a = buffer[(start_frame + i - 1) * 2];
        const double b = buffer[(start_frame + i) * 2];
        largest = std::max(largest, std::fabs(b - a));
    }
    return largest;
}

/** Create an engine for the C ABI tests. */
PhairdjEngine* make_engine() {
    PhairdjEngineConfig cfg{kSampleRate, 128, 2};
    return phairdj_engine_create(&cfg);
}

} // namespace

// ---------------------------------------------------------------------------
// The channel trim scales the deck output
// ---------------------------------------------------------------------------

TEST(Trim, ScalesTheDeckOutput) {
    const std::string path = write_dc_wav("trim_deck_output.wav", kSignalLevel);

    static phairdj::Deck reference;
    make_playing_deck(reference, path);
    const std::vector<float> flat = render_deck(reference, kTestFrames);
    ASSERT_EQ(flat.size(), kTestFrames * 2);
    const double reference_level = level_left_at(flat, kSettleFrames);

    static phairdj::Deck boosted;
    make_playing_deck(boosted, path);
    boosted.set_trim(2.0f);
    EXPECT_FLOAT_EQ(boosted.trim(), 2.0f);
    const std::vector<float> louder = render_deck(boosted, kTestFrames);
    ASSERT_EQ(louder.size(), kTestFrames * 2);

    // The ramp of the trim needs to settle before the level is measured.
    EXPECT_NEAR(level_left_at(louder, kSettleFrames), reference_level * 2.0, 0.01);

    static phairdj::Deck quiet;
    make_playing_deck(quiet, path);
    quiet.set_trim(0.25f);
    EXPECT_FLOAT_EQ(quiet.trim(), 0.25f);
    const std::vector<float> quieter = render_deck(quiet, kTestFrames);
    ASSERT_EQ(quieter.size(), kTestFrames * 2);

    EXPECT_NEAR(level_left_at(quieter, kSettleFrames), reference_level * 0.25, 0.01);
}

TEST(Trim, LeavesTheSignalUntouchedAtUnity) {
    const std::string path = write_dc_wav("trim_unity.wav", kSignalLevel);

    static phairdj::Deck reference;
    make_playing_deck(reference, path);
    const std::vector<float> flat = render_deck(reference, kTestFrames);

    static phairdj::Deck trimmed;
    make_playing_deck(trimmed, path);
    trimmed.set_trim(1.0f);
    const std::vector<float> unity = render_deck(trimmed, kTestFrames);

    ASSERT_EQ(flat.size(), unity.size());
    for (size_t frame = 0; frame < flat.size(); ++frame) {
        EXPECT_FLOAT_EQ(unity[frame], flat[frame]);
    }
}

// ---------------------------------------------------------------------------
// The channel trim is part of the pre-fader tap (AUDIO-009)
// ---------------------------------------------------------------------------

TEST(Trim, ReachesThePreFaderTapOfTheCueBus) {
    const std::string path = write_dc_wav("trim_cue_bus.wav", kSignalLevel);

    static phairdj::Deck deck_a;
    make_playing_deck(deck_a, path);

    auto mixer = make_mixer(&deck_a, nullptr);
    mixer->set_crossfader(0.0f);
    mixer->set_deck_cue(0, true);
    mixer->set_cue_mix(0.0f);
    mixer->set_cue_gain(1.0f);

    // Close the channel fader: the deck disappears from the master output,
    // but the cue bus keeps hearing it.
    deck_a.set_gain(0.0f);

    render_master(*mixer, kSettleFrames);

    const std::vector<float> master = render_master(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(master), 0.0, 1e-6);

    // Without a trim the cue bus carries the signal at its level.
    const std::vector<float> untrimmed = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(untrimmed), kSignalLevel, 0.02);

    // The trim scales the pre-fader tap, so the cue bus carries it as well.
    deck_a.set_trim(2.0f);
    render_master(*mixer, kSettleFrames);
    const std::vector<float> trimmed = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(trimmed), kSignalLevel * 2.0, 0.04);
}

TEST(Trim, ThePreFaderTapCarriesTheTrim) {
    // The tap of the deck chain is the source of the cue bus; it must carry
    // the trim, because the trim sits in front of the tap.
    phairdj::DeckChain chain;
    chain.configure(kSampleRate, phairdj::defaults::SMOOTHING_MS);
    chain.set_trim(2.0f);
    chain.set_fader_gain(0.0f);

    const uint32_t frames = kSettleFrames + 1024;
    std::vector<float> signal(frames * 2, 0.0f);
    std::vector<float> tap(frames * 2, 0.0f);
    for (uint32_t frame = 0; frame < frames; ++frame) {
        signal[frame * 2]     = kSignalLevel;
        signal[frame * 2 + 1] = kSignalLevel;
    }

    chain.process(signal.data(), frames, tap.data());

    // The fader is closed, so the deck output is silent.
    EXPECT_NEAR(level_left_at(signal, kSettleFrames), 0.0, 1e-6);

    // The tap carries the trimmed signal.
    EXPECT_NEAR(level_left_at(tap, kSettleFrames), kSignalLevel * 2.0, 0.02);
}

// ---------------------------------------------------------------------------
// The accepted range
// ---------------------------------------------------------------------------

TEST(Trim, ClampsToTheAcceptedRange) {
    phairdj::DeckChain chain;
    EXPECT_FLOAT_EQ(chain.trim(), phairdj::defaults::TRIM_DEFAULT);

    chain.set_trim(10.0f);
    EXPECT_FLOAT_EQ(chain.trim(), phairdj::defaults::TRIM_MAX);

    chain.set_trim(0.01f);
    EXPECT_FLOAT_EQ(chain.trim(), phairdj::defaults::TRIM_MIN);

    chain.set_trim(-5.0f);
    EXPECT_FLOAT_EQ(chain.trim(), phairdj::defaults::TRIM_MIN);

    chain.set_trim(1.5f);
    EXPECT_FLOAT_EQ(chain.trim(), 1.5f);

    // A value that is not a number is ignored, so the trim stays in place.
    chain.set_trim(std::nanf(""));
    EXPECT_FLOAT_EQ(chain.trim(), 1.5f);
}

// ---------------------------------------------------------------------------
// A change of the trim does not click (MIXER-006)
// ---------------------------------------------------------------------------

TEST(Trim, AStepChangeDoesNotClick) {
    phairdj::DeckChain chain;
    chain.configure(kSampleRate, phairdj::defaults::SMOOTHING_MS);

    const uint32_t frames = 4096;
    std::vector<float> signal(frames * 2, 0.0f);
    for (uint32_t frame = 0; frame < frames; ++frame) {
        signal[frame * 2]     = kSignalLevel;
        signal[frame * 2 + 1] = kSignalLevel;
    }

    // Run the chain for a while, so the trim starts at its default.
    chain.process(signal.data(), frames);
    EXPECT_NEAR(level_left(signal), kSignalLevel, 0.01);

    // Double the trim: the output must ramp up, not jump.
    chain.set_trim(2.0f);
    std::vector<float> ramp(frames * 2, 0.0f);
    for (uint32_t frame = 0; frame < frames; ++frame) {
        ramp[frame * 2]     = kSignalLevel;
        ramp[frame * 2 + 1] = kSignalLevel;
    }
    chain.process(ramp.data(), frames);

    // The ramp changes the signal by a small step per sample; a hard switch
    // would jump by the whole difference of the two levels.
    EXPECT_LE(max_step(ramp, 0, frames), 0.01);
    EXPECT_GT(ramp[(frames - 1) * 2], 0.6f);
}

// ---------------------------------------------------------------------------
// C ABI
// ---------------------------------------------------------------------------

TEST(Trim, TheAbiExposesTheTrim) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    EXPECT_FLOAT_EQ(phairdj_engine_get_trim(engine, 0),
                    phairdj::defaults::TRIM_DEFAULT);

    phairdj_engine_set_trim(engine, 0, 1.5f);
    EXPECT_FLOAT_EQ(phairdj_engine_get_trim(engine, 0), 1.5f);

    // The two decks are independent.
    phairdj_engine_set_trim(engine, 1, 0.5f);
    EXPECT_FLOAT_EQ(phairdj_engine_get_trim(engine, 1), 0.5f);
    EXPECT_FLOAT_EQ(phairdj_engine_get_trim(engine, 0), 1.5f);

    // Values outside the accepted range are clamped.
    phairdj_engine_set_trim(engine, 0, 10.0f);
    EXPECT_FLOAT_EQ(phairdj_engine_get_trim(engine, 0),
                    phairdj::defaults::TRIM_MAX);
    phairdj_engine_set_trim(engine, 0, -1.0f);
    EXPECT_FLOAT_EQ(phairdj_engine_get_trim(engine, 0),
                    phairdj::defaults::TRIM_MIN);

    // An invalid deck index is ignored.
    phairdj_engine_set_trim(engine, 7, 2.0f);
    EXPECT_FLOAT_EQ(phairdj_engine_get_trim(engine, 7),
                    phairdj::defaults::TRIM_DEFAULT);

    phairdj_engine_destroy(engine);
}
