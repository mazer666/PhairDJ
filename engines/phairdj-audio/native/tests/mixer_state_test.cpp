// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * mixer_state_test.cpp — Tests of the mixer state read-back of the C ABI.
 *
 * Covered behaviour:
 *   - a fresh deck reports the neutral state of its mixer chain
 *   - both decks are read back separately
 *   - the equaliser reports its linear gain, up to +10 dB
 *   - a killed band reports the gain it contributes (0.0)
 *   - the filter reports the cutoff of the section that is active
 *   - the resonance, the trim, the fader and the DJ effects are read back
 *   - the crossfader reports its effective position
 *   - an invalid deck index and a null output pointer are refused
 *
 * The tests need neither an audio device nor a track: the read-back reads the
 * parameters the engine holds, not the material a deck plays.
 */

#include "phairdj_engine.h"

#include "mixer_test_support.hpp"

#include <gtest/gtest.h>

#include <cmath>

namespace {

/** The linear gain that corresponds to +10 dB. */
constexpr float kTenDbLinear = 3.16227766f;

/** The resonance the engine starts with (Butterworth). */
constexpr float kDefaultResonance = 0.70710678f;

/** Tolerance of a float comparison (absolute). */
constexpr float kTolerance = 1e-5f;

/** An engine that releases itself. */
class EngineHandle {
public:
    EngineHandle() : engine_(make_engine()) {}

    ~EngineHandle() {
        if (engine_ != nullptr) phairdj_engine_destroy(engine_);
    }

    EngineHandle(const EngineHandle&) = delete;
    EngineHandle& operator=(const EngineHandle&) = delete;

    PhairdjEngine* get() const { return engine_; }

private:
    PhairdjEngine* engine_;
};

/** Read the mixer state of a deck; the state is zeroed before the call. */
PhairdjDeckMixerState read_state(PhairdjEngine* engine, uint32_t deck_index) {
    PhairdjDeckMixerState state{};
    EXPECT_EQ(phairdj_engine_get_deck_mixer_state(engine, deck_index, &state),
              PhairdjResult_Ok);
    return state;
}

} // namespace

// ---------------------------------------------------------------------------
// The neutral state
// ---------------------------------------------------------------------------

TEST(MixerStateTest, a_fresh_deck_reports_the_neutral_state) {
    EngineHandle engine;

    for (uint32_t deck = 0; deck < 2; ++deck) {
        const PhairdjDeckMixerState state = read_state(engine.get(), deck);

        EXPECT_FLOAT_EQ(state.eq_low, 1.0f);
        EXPECT_FLOAT_EQ(state.eq_mid, 1.0f);
        EXPECT_FLOAT_EQ(state.eq_high, 1.0f);
        EXPECT_FLOAT_EQ(state.trim, 1.0f);
        EXPECT_FLOAT_EQ(state.fader, 1.0f);
        EXPECT_FLOAT_EQ(state.filter, 0.0f);
        EXPECT_NEAR(state.filter_resonance, kDefaultResonance, kTolerance);
        EXPECT_FLOAT_EQ(state.filter_cutoff_hz, 0.0f);
        EXPECT_FLOAT_EQ(state.fx_echo_wet, 0.0f);
        EXPECT_FLOAT_EQ(state.fx_reverb_wet, 0.0f);
        EXPECT_FLOAT_EQ(state.fx_mix, 0.0f);
    }
}

// ---------------------------------------------------------------------------
// Both decks
// ---------------------------------------------------------------------------

TEST(MixerStateTest, both_decks_are_read_back_separately) {
    EngineHandle engine;

    ASSERT_EQ(phairdj_engine_set_eq_db(engine.get(), 0, 1, 6.0f), PhairdjResult_Ok);
    phairdj_engine_set_trim(engine.get(), 0, 0.5f);
    phairdj_engine_set_fader(engine.get(), 0, 0.25f);

    const PhairdjDeckMixerState first = read_state(engine.get(), 0);
    const PhairdjDeckMixerState second = read_state(engine.get(), 1);

    // +6 dB is a linear gain of about 2.0.
    EXPECT_NEAR(first.eq_mid, 1.9952623f, 1e-4f);
    EXPECT_FLOAT_EQ(first.trim, 0.5f);
    EXPECT_FLOAT_EQ(first.fader, 0.25f);

    // The second deck was not touched.
    EXPECT_FLOAT_EQ(second.eq_mid, 1.0f);
    EXPECT_FLOAT_EQ(second.trim, 1.0f);
    EXPECT_FLOAT_EQ(second.fader, 1.0f);
}

// ---------------------------------------------------------------------------
// Equaliser
// ---------------------------------------------------------------------------

TEST(MixerStateTest, the_equaliser_reads_back_up_to_ten_decibels) {
    EngineHandle engine;

    ASSERT_EQ(phairdj_engine_set_eq_db(engine.get(), 0, 0, 10.0f), PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_set_eq_db(engine.get(), 0, 1, -12.0f), PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_set_eq_db(engine.get(), 0, 2, 3.0f), PhairdjResult_Ok);

    const PhairdjDeckMixerState state = read_state(engine.get(), 0);

    EXPECT_NEAR(state.eq_low, kTenDbLinear, kTolerance);
    EXPECT_NEAR(state.eq_mid, 0.2511886f, 1e-5f);
    EXPECT_NEAR(state.eq_high, 1.4125375f, 1e-5f);
}

TEST(MixerStateTest, a_killed_band_reports_the_gain_it_contributes) {
    EngineHandle engine;

    ASSERT_EQ(phairdj_engine_set_eq_db(engine.get(), 0, 2, 10.0f), PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_set_eq_kill(engine.get(), 0, 2, 1), PhairdjResult_Ok);

    const PhairdjDeckMixerState state = read_state(engine.get(), 0);

    EXPECT_FLOAT_EQ(state.eq_high, 0.0f);
    EXPECT_FLOAT_EQ(state.eq_low, 1.0f);
}

// ---------------------------------------------------------------------------
// Filter
// ---------------------------------------------------------------------------

TEST(MixerStateTest, the_filter_reports_the_cutoff_of_the_active_section) {
    EngineHandle engine;

    // Bypassed: no section is active.
    EXPECT_FLOAT_EQ(read_state(engine.get(), 0).filter_cutoff_hz, 0.0f);

    // Low-pass at the end of its sweep: 50 Hz.
    ASSERT_EQ(phairdj_engine_set_filter(engine.get(), 0, -1.0f), PhairdjResult_Ok);
    PhairdjDeckMixerState state = read_state(engine.get(), 0);
    EXPECT_FLOAT_EQ(state.filter, -1.0f);
    EXPECT_NEAR(state.filter_cutoff_hz, 50.0f, 0.1f);

    // High-pass at the end of its sweep: 20 kHz.
    ASSERT_EQ(phairdj_engine_set_filter(engine.get(), 0, 1.0f), PhairdjResult_Ok);
    state = read_state(engine.get(), 0);
    EXPECT_FLOAT_EQ(state.filter, 1.0f);
    EXPECT_NEAR(state.filter_cutoff_hz, 20000.0f, 1.0f);

    // The middle of the sweep: 1 kHz.
    ASSERT_EQ(phairdj_engine_set_filter(engine.get(), 0, -0.5f), PhairdjResult_Ok);
    state = read_state(engine.get(), 0);
    EXPECT_NEAR(state.filter_cutoff_hz, 1000.0f, 1.0f);

    // Back to bypass.
    ASSERT_EQ(phairdj_engine_set_filter(engine.get(), 0, 0.0f), PhairdjResult_Ok);
    EXPECT_FLOAT_EQ(read_state(engine.get(), 0).filter_cutoff_hz, 0.0f);
}

TEST(MixerStateTest, the_resonance_is_read_back) {
    EngineHandle engine;

    ASSERT_EQ(phairdj_engine_set_filter_resonance(engine.get(), 0, 8.0f),
              PhairdjResult_Ok);

    EXPECT_NEAR(read_state(engine.get(), 0).filter_resonance, 8.0f, kTolerance);
}

// ---------------------------------------------------------------------------
// DJ effects
// ---------------------------------------------------------------------------

TEST(MixerStateTest, the_effects_are_read_back) {
    EngineHandle engine;

    ASSERT_EQ(phairdj_engine_set_fx_echo(engine.get(), 0, 0.4f, 0.3f, 250.0f),
              PhairdjResult_Ok);
    ASSERT_EQ(phairdj_engine_set_fx_reverb(engine.get(), 0, 0.7f, 0.5f),
              PhairdjResult_Ok);

    const PhairdjDeckMixerState state = read_state(engine.get(), 0);

    EXPECT_NEAR(state.fx_echo_wet, 0.4f, kTolerance);
    EXPECT_NEAR(state.fx_reverb_wet, 0.7f, kTolerance);
    // The combined level is the larger of the two wet mixes.
    EXPECT_NEAR(state.fx_mix, 0.7f, kTolerance);
}

// ---------------------------------------------------------------------------
// Crossfader
// ---------------------------------------------------------------------------

TEST(MixerStateTest, the_crossfader_reports_its_effective_position) {
    EngineHandle engine;

    float position = -1.0f;
    ASSERT_EQ(phairdj_engine_get_crossfader(engine.get(), &position), PhairdjResult_Ok);
    // The engine starts in the centre of the travel.
    EXPECT_NEAR(position, 0.5f, kTolerance);

    phairdj_engine_set_crossfader(engine.get(), 0.25f);
    ASSERT_EQ(phairdj_engine_get_crossfader(engine.get(), &position), PhairdjResult_Ok);
    EXPECT_NEAR(position, 0.25f, kTolerance);

    // A value outside the travel is clamped, not refused.
    phairdj_engine_set_crossfader(engine.get(), 2.0f);
    ASSERT_EQ(phairdj_engine_get_crossfader(engine.get(), &position), PhairdjResult_Ok);
    EXPECT_NEAR(position, 1.0f, kTolerance);

    phairdj_engine_set_crossfader(engine.get(), -1.0f);
    ASSERT_EQ(phairdj_engine_get_crossfader(engine.get(), &position), PhairdjResult_Ok);
    EXPECT_NEAR(position, 0.0f, kTolerance);
}

// ---------------------------------------------------------------------------
// Refused calls
// ---------------------------------------------------------------------------

TEST(MixerStateTest, an_invalid_deck_index_is_refused) {
    EngineHandle engine;

    PhairdjDeckMixerState state{};
    EXPECT_EQ(phairdj_engine_get_deck_mixer_state(engine.get(), 2, &state),
              PhairdjResult_InvalidArg);
}

TEST(MixerStateTest, a_null_output_pointer_is_refused) {
    EngineHandle engine;

    EXPECT_EQ(phairdj_engine_get_deck_mixer_state(engine.get(), 0, nullptr),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_get_crossfader(engine.get(), nullptr),
              PhairdjResult_InvalidArg);
}
