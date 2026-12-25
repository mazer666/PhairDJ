// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * platter_test.cpp — The jog bend and the vinyl brake of a deck.
 *
 * The tests drive the deck directly (not through the engine), so the
 * measurement never depends on an audio device being present.
 *
 *   - The jog bend multiplies the effective speed of the deck.  The test
 *     measures how far the playhead advances per output frame and compares
 *     it with the tempo ratio of the user, which the jog bend must not
 *     touch.
 *   - The vinyl brake is a deceleration ramp.  The test measures the speed
 *     of every block of the ramp, checks that the ramp falls smoothly, that
 *     the deck pauses at its end and that the signal neither clicks nor
 *     produces a NaN.
 */

#include "deck.hpp"
#include "mixer_test_support.hpp"
#include "phairdj_engine.h"

#include <gtest/gtest.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <string>
#include <vector>

namespace {

/** Frames of the test signal (2 s at 44.1 kHz). */
constexpr uint32_t TRACK_FRAMES = 2 * 44100;

/** Frames the tests render per block. */
constexpr uint32_t BLOCK_FRAMES = 256;

/** Frames the speed measurements render. */
constexpr uint32_t MEASURE_FRAMES = 4410;

/** The ramp signal: the value identifies the position in the file. */
std::string ramp_track(const std::string& name) {
    return write_wav(name, TRACK_FRAMES, [](uint32_t frame, float& l, float& r) {
        l = ramp_value(frame);
        r = l;
    });
}

/** A constant signal: it shows the gain of the deck without any transient. */
std::string dc_track(const std::string& name) {
    return write_wav(name, TRACK_FRAMES, [](uint32_t, float& l, float& r) {
        l = 0.5f;
        r = 0.5f;
    });
}

/**
 * Render `frames` output frames and report how far the playhead moved.
 *
 * The returned value is the number of source frames the deck consumed; the
 * ratio to `frames` is the speed of the deck.
 */
uint64_t render_and_measure(phairdj::Deck& deck, uint32_t frames,
                             std::vector<float>* signal = nullptr,
                             uint32_t* rendered = nullptr) {
    const uint64_t before = deck.position();
    std::vector<float> block(BLOCK_FRAMES * 2, 0.0f);

    uint32_t done = 0;
    while (done < frames) {
        std::fill(block.begin(), block.end(), 0.0f);
        const uint32_t got = deck.mix_into(block.data(), BLOCK_FRAMES);
        if (got == 0) break;
        if (signal != nullptr) {
            signal->insert(signal->end(), block.begin(),
                           block.begin() + static_cast<std::ptrdiff_t>(got * 2));
        }
        done += got;
    }
    if (rendered != nullptr) *rendered = done;
    return deck.position() - before;
}

/** The speed of the deck: source frames per output frame. */
double measure_speed(phairdj::Deck& deck, uint32_t frames) {
    uint32_t rendered = 0;
    const uint64_t moved = render_and_measure(deck, frames, nullptr, &rendered);
    if (rendered == 0) return 0.0;
    return static_cast<double>(moved) / static_cast<double>(rendered);
}

/** Load a track and let the deck fill its buffers. */
void prepare(phairdj::Deck& deck, const std::string& path) {
    ASSERT_TRUE(deck.load(path, kSampleRate));
    deck.play();
    ASSERT_TRUE(deck.wait_until_buffered(TRACK_FRAMES, 5000));
}

} // namespace

// ---------------------------------------------------------------------------
// The jog bend
// ---------------------------------------------------------------------------

TEST(Platter, TheJogBendSpeedsTheDeckUp) {
    const std::string path = ramp_track("phairdj_platter_fast.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);

    deck.set_jog_bend(1.5f);

    // The deck consumed 1.5 source frames per output frame.
    EXPECT_NEAR(measure_speed(deck, MEASURE_FRAMES), 1.5, 0.02);

    std::filesystem::remove(path);
}

TEST(Platter, TheJogBendSlowsTheDeckDown) {
    const std::string path = ramp_track("phairdj_platter_slow.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);

    deck.set_jog_bend(0.5f);
    EXPECT_NEAR(measure_speed(deck, MEASURE_FRAMES), 0.5, 0.02);

    std::filesystem::remove(path);
}

TEST(Platter, TheJogBendLeavesTheTempoRatioAlone) {
    const std::string path = ramp_track("phairdj_platter_tempo.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);
    deck.set_pitch(1.2f);

    deck.set_jog_bend(1.5f);
    const double speed = measure_speed(deck, MEASURE_FRAMES);

    // The tempo ratio of the user is untouched by the jog bend.
    EXPECT_NEAR(deck.get_pitch(), 1.2f, 1e-5f);

    // The effective speed is the tempo ratio multiplied by the jog bend.
    EXPECT_NEAR(speed, 1.2 * 1.5, 0.03);

    std::filesystem::remove(path);
}

TEST(Platter, TheJogBendIsClamped) {
    const std::string path = ramp_track("phairdj_platter_clamp.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);

    deck.set_jog_bend(9.0f);
    EXPECT_NEAR(deck.jog_bend(), 1.5f, 1e-5f);

    deck.set_jog_bend(0.01f);
    EXPECT_NEAR(deck.jog_bend(), 0.5f, 1e-5f);

    // A NaN would poison the speed of the deck.
    deck.set_jog_bend(std::nanf(""));
    EXPECT_NEAR(deck.jog_bend(), 1.0f, 1e-5f);

    std::filesystem::remove(path);
}

TEST(Platter, ReleasingTheJogBendRestoresTheSpeed) {
    const std::string path = ramp_track("phairdj_platter_release.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);

    // The deck is bent...
    deck.set_jog_bend(1.5f);
    const double bent_speed = measure_speed(deck, MEASURE_FRAMES);

    // ...and released again: the deck plays at the speed of its tempo
    // ratio, which is 1.0.
    deck.set_jog_bend(1.0f);
    const double released_speed = measure_speed(deck, MEASURE_FRAMES);

    EXPECT_NEAR(bent_speed, 1.5, 0.02);
    EXPECT_NEAR(released_speed, 1.0, 0.02);

    std::filesystem::remove(path);
}

// ---------------------------------------------------------------------------
// The vinyl brake
// ---------------------------------------------------------------------------

TEST(Platter, TheVinylBrakePausesTheDeck) {
    const std::string path = ramp_track("phairdj_platter_brake.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);

    // The brake lasts 200 ms.
    ASSERT_TRUE(deck.start_vinyl_brake(200));

    // The request is picked up by the audio callback.
    EXPECT_FALSE(deck.vinyl_braking());
    render_and_measure(deck, 1024);
    EXPECT_TRUE(deck.vinyl_braking());

    // The deck has to stop on its own.
    for (int attempt = 0; attempt < 200 && deck.is_playing(); ++attempt) {
        render_and_measure(deck, 1024);
    }
    EXPECT_FALSE(deck.is_playing());
    EXPECT_FALSE(deck.vinyl_braking());

    std::filesystem::remove(path);
}

TEST(Platter, TheVinylBrakeDeceleratesSmoothly) {
    const std::string path = ramp_track("phairdj_platter_ramp.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);

    ASSERT_TRUE(deck.start_vinyl_brake(400));

    std::vector<double> speeds;
    for (int block = 0; block < 20; ++block) {
        const uint64_t moved = render_and_measure(deck, 1024);
        speeds.push_back(static_cast<double>(moved) / 1024.0);
    }

    ASSERT_GE(speeds.size(), 4u);

    // The speed falls from block to block and ends at zero.
    for (std::size_t i = 1; i < speeds.size(); ++i) {
        EXPECT_LE(speeds[i], speeds[i - 1] + 1e-6)
            << "the brake must not speed the deck up (block " << i << ")";
    }
    EXPECT_LT(speeds.back(), 0.2);
    EXPECT_FALSE(deck.is_playing());

    std::filesystem::remove(path);
}

TEST(Platter, TheVinylBrakeDoesNotClick) {
    const std::string path = dc_track("phairdj_platter_click.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);

    ASSERT_TRUE(deck.start_vinyl_brake(300));

    std::vector<float> signal;
    render_and_measure(deck, 4410, &signal);
    render_and_measure(deck, 4410, &signal);

    ASSERT_FALSE(signal.empty());

    // No NaN and no infinity in the rendered signal.
    for (float sample : signal) {
        ASSERT_TRUE(std::isfinite(sample)) << "the brake must not produce a NaN";
    }

    // The signal of a constant track is constant until the fade-out at the
    // end of the ramp; the fade must not step.
    const double largest_step = max_step(signal, 0,
                                         static_cast<uint32_t>(signal.size() / 2));
    EXPECT_LT(largest_step, 0.01) << "the brake must not click";

    std::filesystem::remove(path);
}

TEST(Platter, TheDeckPlaysNormallyAfterTheBrake) {
    const std::string path = ramp_track("phairdj_platter_after.wav");
    ASSERT_FALSE(path.empty());

    phairdj::Deck deck;
    prepare(deck, path);

    ASSERT_TRUE(deck.start_vinyl_brake(200));
    for (int attempt = 0; attempt < 200 && deck.is_playing(); ++attempt) {
        render_and_measure(deck, 1024);
    }
    ASSERT_FALSE(deck.is_playing());

    // The ramp was reset: the next playback runs at the normal speed.
    deck.play();
    EXPECT_NEAR(measure_speed(deck, MEASURE_FRAMES), 1.0, 0.02);

    std::filesystem::remove(path);
}

// ---------------------------------------------------------------------------
// The C ABI
// ---------------------------------------------------------------------------

TEST(Platter, TheControlPlaneRejectsInvalidArguments) {
    EXPECT_EQ(phairdj_engine_set_jog_bend(nullptr, 0, 1.2f), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_get_jog_bend(nullptr, 0), 1.0f);
    EXPECT_EQ(phairdj_engine_vinyl_brake(nullptr, 0, 100), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_is_vinyl_braking(nullptr, 0), 0);

    PhairdjEngineConfig cfg{kSampleRate, 128, 2};
    PhairdjEngine* engine = phairdj_engine_create(&cfg);
    ASSERT_NE(engine, nullptr);

    EXPECT_EQ(phairdj_engine_set_jog_bend(engine, 7, 1.2f), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_get_jog_bend(engine, 7), 1.0f);
    EXPECT_EQ(phairdj_engine_vinyl_brake(engine, 7, 100), PhairdjResult_InvalidArg);

    // The jog bend is read back.
    EXPECT_EQ(phairdj_engine_set_jog_bend(engine, 0, 1.25f), PhairdjResult_Ok);
    EXPECT_NEAR(phairdj_engine_get_jog_bend(engine, 0), 1.25f, 1e-5f);

    // A deck that does not play has nothing to brake.
    EXPECT_EQ(phairdj_engine_vinyl_brake(engine, 0, 100), PhairdjResult_NotReady);

    // The two decks are independent.
    EXPECT_EQ(phairdj_engine_set_jog_bend(engine, 1, 0.75f), PhairdjResult_Ok);
    EXPECT_NEAR(phairdj_engine_get_jog_bend(engine, 1), 0.75f, 1e-5f);
    EXPECT_NEAR(phairdj_engine_get_jog_bend(engine, 0), 1.25f, 1e-5f);

    phairdj_engine_destroy(engine);
}
