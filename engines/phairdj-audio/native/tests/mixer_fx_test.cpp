// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * mixer_fx_test.cpp — Tests for the engine level of the mixer chain.
 *
 * Covered requirements:
 *   MIXER-005  master gain and limiter
 *   MIXER-007  panic mute
 *   DECK-003   cue points
 *   DECK-004   loop region
 *   AC-M2-09   level meters reflect the real engine state
 *
 * The tests render the engine offline through phairdj_engine_render_block()
 * and check the C ABI; they do not need an audio device.  The deck-level
 * tests live in mixer_dsp_test.cpp, the shared helpers in
 * mixer_test_support.hpp.
 */

#include "mixer_test_support.hpp"

// ---------------------------------------------------------------------------
// Panic mute (MIXER-007)
// ---------------------------------------------------------------------------

TEST(PanicMute, MutesTheMasterOutput) {
    const std::string path = write_dc_wav("panic.wav", 1.0f);

    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    ASSERT_EQ(phairdj_engine_load(engine, 0, path.c_str()), PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_play(engine, 0), PhairdjResult_Ok);

    std::vector<float> block(kRenderChunk * 2, 0.0f);
    render_until_ready(engine, block, kRenderChunk);
    ASSERT_EQ(phairdj_engine_render_block(engine, block.data(), kRenderChunk),
              PhairdjResult_Ok);
    EXPECT_GT(std::fabs(block[0]), 0.1f);

    EXPECT_EQ(phairdj_engine_is_panic_muted(engine), 0);
    phairdj_engine_set_panic_mute(engine, 1);
    EXPECT_EQ(phairdj_engine_is_panic_muted(engine), 1);

    std::vector<float> muted(kRenderChunk * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_block(engine, muted.data(), kRenderChunk),
              PhairdjResult_Ok);
    for (float sample : muted) EXPECT_EQ(sample, 0.0f);

    // Releasing the mute ramps the master gain back up.
    phairdj_engine_set_panic_mute(engine, 0);
    EXPECT_EQ(phairdj_engine_is_panic_muted(engine), 0);
    std::vector<float> released(kRenderChunk * 2, 0.0f);
    ASSERT_EQ(phairdj_engine_render_block(engine, released.data(), kRenderChunk),
              PhairdjResult_Ok);
    EXPECT_GT(std::fabs(released[(kRenderChunk - 1) * 2]), 0.1f);

    phairdj_engine_destroy(engine);
}

// ---------------------------------------------------------------------------
// Level meters (AC-M2-09)
// ---------------------------------------------------------------------------

TEST(Meters, DeckAndMasterLevelsReflectTheSignal) {
    const std::string path = write_dc_wav("meters.wav", 1.0f);

    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    ASSERT_EQ(phairdj_engine_load(engine, 0, path.c_str()), PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_play(engine, 0), PhairdjResult_Ok);

    std::vector<float> block(kRenderChunk * 2, 0.0f);
    render_until_ready(engine, block, kRenderChunk);
    ASSERT_EQ(phairdj_engine_render_block(engine, block.data(), kRenderChunk),
              PhairdjResult_Ok);

    float deck_left = 0.0f;
    float deck_right = 0.0f;
    ASSERT_EQ(phairdj_engine_get_deck_levels(engine, 0, &deck_left, &deck_right),
              PhairdjResult_Ok);
    // The deck output carries the full signal.
    EXPECT_NEAR(deck_left, 1.0f, 0.05);
    EXPECT_NEAR(deck_right, 1.0f, 0.05);

    float master_left = 0.0f;
    float master_right = 0.0f;
    ASSERT_EQ(phairdj_engine_get_master_levels(engine, &master_left, &master_right),
              PhairdjResult_Ok);
    // The crossfader sits in the centre, so the deck reaches the master with
    // the equal-power factor of 0.707.
    EXPECT_NEAR(master_left, 0.7071f, 0.05);
    EXPECT_NEAR(master_right, 0.7071f, 0.05);

    phairdj_engine_destroy(engine);
}

// ---------------------------------------------------------------------------
// Cue points (DECK-003)
// ---------------------------------------------------------------------------

TEST(Cue, SetAndJumpToACuePoint) {
    const std::string path = write_ramp_wav("cue.wav");

    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    ASSERT_EQ(phairdj_engine_load(engine, 0, path.c_str()), PhairdjResult_Ok);

    // An empty slot cannot be recalled.
    EXPECT_EQ(phairdj_engine_jump_to_cue(engine, 0, 3), PhairdjResult_NotReady);

    ASSERT_EQ(phairdj_engine_set_cue(engine, 0, 3, 12345), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_jump_to_cue(engine, 0, 3), PhairdjResult_Ok);

    // The seek is executed by the prefetch thread.
    bool jumped = false;
    for (int attempt = 0; attempt < 500 && !jumped; ++attempt) {
        jumped = phairdj_engine_position(engine, 0) == 12345;
        if (!jumped) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }
    EXPECT_TRUE(jumped);
    EXPECT_EQ(phairdj_engine_position(engine, 0), 12345u);

    // Clearing the slot makes the cue unreachable again.
    EXPECT_EQ(phairdj_engine_clear_cue(engine, 0, 3), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_jump_to_cue(engine, 0, 3), PhairdjResult_NotReady);

    phairdj_engine_destroy(engine);
}

TEST(Cue, InvalidSlotIsRefused) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    EXPECT_EQ(phairdj_engine_set_cue(engine, 0, 8, 100), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_clear_cue(engine, 0, 99), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_jump_to_cue(engine, 0, 8), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_cue(engine, 7, 0, 100), PhairdjResult_InvalidArg);
    phairdj_engine_destroy(engine);
}

// ---------------------------------------------------------------------------
// Loop region (DECK-004)
// ---------------------------------------------------------------------------

TEST(Loop, PlaybackRepeatsTheRegionAndStaysInsideIt) {
    const std::string path = write_ramp_wav("loop.wav");

    static phairdj::Deck deck;
    ASSERT_TRUE(deck.load(path, kSampleRate));

    // A region of zero length is refused.
    EXPECT_FALSE(deck.set_loop(1000, 1000, true));
    EXPECT_FALSE(deck.set_loop(2000, 1000, true));

    ASSERT_TRUE(deck.set_loop(1000, 2000, true));
    deck.play();

    // The seek to the in-point is executed by the prefetch thread.
    bool anchored = false;
    for (int attempt = 0; attempt < 500 && !anchored; ++attempt) {
        anchored = deck.position() == 1000;
        if (!anchored) std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }
    ASSERT_TRUE(anchored);
    ASSERT_TRUE(deck.wait_until_buffered(2000, 5000));

    const std::vector<float> rendered = render_deck(deck, 1500);
    ASSERT_EQ(rendered.size(), 1500 * 2);

    // The region repeats: the frames after the out-point are the frames of
    // the in-point again.
    for (uint32_t i = 0; i < 1500; ++i) {
        const float expected = ramp_value(1000u + (i % 1000u));
        EXPECT_NEAR(rendered[i * 2], expected, 1e-5);
    }

    // The playback position wraps around the out-point as well.
    EXPECT_EQ(deck.position(), 1500u);

    deck.clear_loop();
    EXPECT_FALSE(deck.loop_enabled());
}

// ---------------------------------------------------------------------------
// Underrun counter
// ---------------------------------------------------------------------------

TEST(Underrun, CounterIncreasesWhenTheBufferRunsDry) {
    const std::string path = write_ramp_wav("underrun.wav");

    static phairdj::Deck deck;
    ASSERT_TRUE(deck.load(path, kSampleRate));
    // The loop keeps the producer running when the file is exhausted.
    ASSERT_TRUE(deck.set_loop(0, kTestFrames, true));
    deck.play();
    ASSERT_TRUE(deck.wait_until_buffered(kTestFrames, 5000));
    EXPECT_EQ(deck.underrun_count(), 0u);

    // Let the producer finish its fill and go back to sleep.
    std::this_thread::sleep_for(std::chrono::milliseconds(50));

    // Twice the speed drains the ring faster than the producer refills it.
    deck.set_pitch(2.0f);
    std::vector<float> block(kRenderChunk * 2, 0.0f);
    for (int round = 0; round < 200; ++round) {
        std::fill(block.begin(), block.end(), 0.0f);
        deck.mix_into(block.data(), kRenderChunk);
    }
    EXPECT_GT(deck.underrun_count(), 0u);
}

// ---------------------------------------------------------------------------
// Offline rendering
// ---------------------------------------------------------------------------

TEST(RenderBlock, RendersTheMasterSignal) {
    // Four seconds of a constant signal: the measurement renders a few
    // blocks until the ramps have settled, and the file must not end in the
    // middle of the measurement.
    const std::string path = write_wav("render.wav", 4 * kSampleRate,
                                        [](uint32_t, float& l, float& r) {
                                            l = 1.0f;
                                            r = 1.0f;
                                        });

    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    ASSERT_EQ(phairdj_engine_load(engine, 0, path.c_str()), PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_play(engine, 0), PhairdjResult_Ok);

    std::vector<float> block(kRenderChunk * 2, 0.0f);
    render_until_ready(engine, block, kRenderChunk);
    // The deck reaches the master with the equal-power factor of 0.707.
    const float level = render_until_stable(engine, block, kRenderChunk);
    EXPECT_NEAR(level, 0.7071f, 0.02);
    EXPECT_NEAR(std::fabs(block[1]), 0.7071f, 0.02);

    phairdj_engine_destroy(engine);
}

TEST(RenderBlock, RejectsInvalidArguments) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    std::vector<float> block(kRenderChunk * 2, 0.0f);

    EXPECT_EQ(phairdj_engine_render_block(engine, nullptr, 128),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_render_block(engine, block.data(), 0),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_render_block(engine, block.data(),
                                          PHAIRDJ_MAX_RENDER_FRAMES + 1u),
              PhairdjResult_InvalidArg);

    phairdj_engine_destroy(engine);
}

// ---------------------------------------------------------------------------
// Equaliser, filter and smoothing through the C ABI
// ---------------------------------------------------------------------------

TEST(Abi, EqualiserAndFilterSettersValidateTheirArguments) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    EXPECT_EQ(phairdj_engine_set_eq(engine, 0, PHAIRDJ_EQ_BAND_COUNT, 1.0f),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_eq_db(engine, 0, 9, 0.0f),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_eq_kill(engine, 0, 9, 1),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_eq(engine, 2, 0, 1.0f), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_filter(engine, 5, 0.5f), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_filter_resonance(engine, 5, 1.0f),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_smoothing_ms(engine, 5.0f), PhairdjResult_Ok);

    // The valid calls are accepted.
    EXPECT_EQ(phairdj_engine_set_eq(engine, 0, 0, 1.0f), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_set_eq_db(engine, 0, 1, -6.0f), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_set_eq_kill(engine, 0, 2, 1), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_set_eq_kill(engine, 0, 2, 0), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_set_filter(engine, 0, -0.5f), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_set_filter_resonance(engine, 0, 2.0f),
              PhairdjResult_Ok);

    phairdj_engine_destroy(engine);
}

TEST(Abi, LoopRefusesAnEmptyRegion) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);
    EXPECT_EQ(phairdj_engine_set_loop(engine, 0, 100, 100, 1),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_loop(engine, 0, 200, 100, 1),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_loop(engine, 0, 100, 200, 1), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_clear_loop(engine, 0), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_set_loop(engine, 9, 100, 200, 1),
              PhairdjResult_InvalidArg);
    phairdj_engine_destroy(engine);
}

TEST(Abi, NewFunctionsHandleANullEngine) {
    float left = 0.0f;
    float right = 0.0f;

    phairdj_engine_set_panic_mute(nullptr, 1);
    EXPECT_EQ(phairdj_engine_is_panic_muted(nullptr), 0);
    EXPECT_EQ(phairdj_engine_get_deck_levels(nullptr, 0, &left, &right),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_get_master_levels(nullptr, &left, &right),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_eq(nullptr, 0, 0, 1.0f), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_eq_db(nullptr, 0, 0, 0.0f), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_eq_kill(nullptr, 0, 0, 1), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_filter(nullptr, 0, 0.0f), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_filter_resonance(nullptr, 0, 1.0f),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_smoothing_ms(nullptr, 10.0f),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_cue(nullptr, 0, 0, 0), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_clear_cue(nullptr, 0, 0), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_jump_to_cue(nullptr, 0, 0), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_set_loop(nullptr, 0, 0, 100, 1),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_clear_loop(nullptr, 0), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_underrun_count(nullptr), 0u);
    EXPECT_EQ(phairdj_engine_render_block(nullptr, &left, 16),
              PhairdjResult_InvalidArg);
}
