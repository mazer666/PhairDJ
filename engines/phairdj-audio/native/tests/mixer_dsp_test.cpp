// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * mixer_dsp_test.cpp — Tests for the deck chain of the native engine.
 *
 * Covered requirements:
 *   MIXER-001  per-deck equaliser (gain, band kill)
 *   MIXER-002  channel filter (low-pass, high-pass, bypass)
 *   MIXER-006  click-free parameter changes (fader, master, crossfader)
 *
 * The tests drive the deck chain directly; they do not need an audio device.
 * The engine-level tests live in mixer_fx_test.cpp, the shared helpers in
 * mixer_test_support.hpp.
 */

#include "mixer_test_support.hpp"

#include <array>

// ---------------------------------------------------------------------------
// Equaliser (MIXER-001)
// ---------------------------------------------------------------------------

TEST(Eq, MidBandGainMatchesTheSettingAtTheBandCentre) {
    const std::string path = write_sine_wav("eq_mid.wav", 1000.0);

    static phairdj::Deck reference;
    make_playing_deck(reference, path);
    const std::vector<float> flat = render_deck(reference, kTestFrames);
    ASSERT_EQ(flat.size(), kTestFrames * 2);

    static phairdj::Deck boosted;
    make_playing_deck(boosted, path);
    boosted.set_eq_gain(phairdj::EQ_BAND_MID,
                        static_cast<float>(phairdj::db_to_linear(6.0)));
    const std::vector<float> equalised = render_deck(boosted, kTestFrames);
    ASSERT_EQ(equalised.size(), kTestFrames * 2);

    const double reference_rms = rms(flat, kSkipFrames, kTestFrames - kSkipFrames);
    const double equalised_rms = rms(equalised, kSkipFrames, kTestFrames - kSkipFrames);
    const double gain_db = 20.0 * std::log10(equalised_rms / reference_rms);
    EXPECT_NEAR(gain_db, 6.0, 1.0);
}

TEST(Eq, LowShelfGainMatchesTheSetting) {
    const std::string path = write_sine_wav("eq_low.wav", 30.0);

    static phairdj::Deck reference;
    make_playing_deck(reference, path);
    const std::vector<float> flat = render_deck(reference, kTestFrames);
    ASSERT_EQ(flat.size(), kTestFrames * 2);

    static phairdj::Deck boosted;
    make_playing_deck(boosted, path);
    boosted.set_eq_gain(phairdj::EQ_BAND_LOW,
                        static_cast<float>(phairdj::db_to_linear(10.0)));
    const std::vector<float> equalised = render_deck(boosted, kTestFrames);
    ASSERT_EQ(equalised.size(), kTestFrames * 2);

    const double reference_rms = rms(flat, kSkipFrames, kTestFrames - kSkipFrames);
    const double equalised_rms = rms(equalised, kSkipFrames, kTestFrames - kSkipFrames);
    const double gain_db = 20.0 * std::log10(equalised_rms / reference_rms);
    EXPECT_NEAR(gain_db, 10.0, 1.5);
}

TEST(Eq, HighShelfGainMatchesTheSetting) {
    const std::string path = write_sine_wav("eq_high.wav", 16000.0);

    static phairdj::Deck reference;
    make_playing_deck(reference, path);
    const std::vector<float> flat = render_deck(reference, kTestFrames);
    ASSERT_EQ(flat.size(), kTestFrames * 2);

    static phairdj::Deck boosted;
    make_playing_deck(boosted, path);
    boosted.set_eq_gain(phairdj::EQ_BAND_HIGH,
                        static_cast<float>(phairdj::db_to_linear(10.0)));
    const std::vector<float> equalised = render_deck(boosted, kTestFrames);
    ASSERT_EQ(equalised.size(), kTestFrames * 2);

    const double reference_rms = rms(flat, kSkipFrames, kTestFrames - kSkipFrames);
    const double equalised_rms = rms(equalised, kSkipFrames, kTestFrames - kSkipFrames);
    const double gain_db = 20.0 * std::log10(equalised_rms / reference_rms);
    EXPECT_NEAR(gain_db, 10.0, 1.5);
}

TEST(Eq, KillAttenuatesTheBandByAtLeast30Db) {
    const std::string path = write_sine_wav("eq_kill.wav", 100.0);

    static phairdj::Deck reference;
    make_playing_deck(reference, path);
    const std::vector<float> flat = render_deck(reference, kTestFrames);
    ASSERT_EQ(flat.size(), kTestFrames * 2);

    static phairdj::Deck killed;
    make_playing_deck(killed, path);
    killed.set_eq_kill(phairdj::EQ_BAND_LOW, true);
    const std::vector<float> muted = render_deck(killed, kTestFrames);
    ASSERT_EQ(muted.size(), kTestFrames * 2);

    const double reference_rms = rms(flat, kSkipFrames, kTestFrames - kSkipFrames);
    const double muted_rms = rms(muted, kSkipFrames, kTestFrames - kSkipFrames);
    const double attenuation_db = 20.0 * std::log10(reference_rms / muted_rms);
    EXPECT_GE(attenuation_db, 30.0);
}

// ---------------------------------------------------------------------------
// Filter (MIXER-002)
// ---------------------------------------------------------------------------

TEST(Filter, LowPassAttenuatesAboveTheCutoff) {
    const std::string path = write_sine_wav("filter_lp.wav", 1000.0);

    static phairdj::Deck reference;
    make_playing_deck(reference, path);
    const std::vector<float> flat = render_deck(reference, kTestFrames);
    ASSERT_EQ(flat.size(), kTestFrames * 2);

    static phairdj::Deck filtered;
    make_playing_deck(filtered, path);
    filtered.set_filter(-1.0f);
    const std::vector<float> processed = render_deck(filtered, kTestFrames);
    ASSERT_EQ(processed.size(), kTestFrames * 2);

    const double reference_rms = rms(flat, kSkipFrames, kTestFrames - kSkipFrames);
    const double filtered_rms = rms(processed, kSkipFrames, kTestFrames - kSkipFrames);
    const double attenuation_db = 20.0 * std::log10(reference_rms / filtered_rms);
    EXPECT_GE(attenuation_db, 12.0);
}

TEST(Filter, HighPassAttenuatesBelowTheCutoff) {
    const std::string path = write_sine_wav("filter_hp.wav", 100.0);

    static phairdj::Deck reference;
    make_playing_deck(reference, path);
    const std::vector<float> flat = render_deck(reference, kTestFrames);
    ASSERT_EQ(flat.size(), kTestFrames * 2);

    static phairdj::Deck filtered;
    make_playing_deck(filtered, path);
    filtered.set_filter(1.0f);
    const std::vector<float> processed = render_deck(filtered, kTestFrames);
    ASSERT_EQ(processed.size(), kTestFrames * 2);

    const double reference_rms = rms(flat, kSkipFrames, kTestFrames - kSkipFrames);
    const double filtered_rms = rms(processed, kSkipFrames, kTestFrames - kSkipFrames);
    const double attenuation_db = 20.0 * std::log10(reference_rms / filtered_rms);
    EXPECT_GE(attenuation_db, 12.0);
}

TEST(Filter, BypassLeavesTheSignalUntouched) {
    const std::string path = write_sine_wav("filter_bypass.wav", 1000.0);

    static phairdj::Deck deck;
    make_playing_deck(deck, path);
    deck.set_filter(0.0f);
    const std::vector<float> rendered = render_deck(deck, kTestFrames);
    ASSERT_EQ(rendered.size(), kTestFrames * 2);

    // The equaliser is flat and the fader is at unity, so the deck output is
    // the file content, quantised to 16 bit.
    for (uint32_t frame = 0; frame < kTestFrames; ++frame) {
        const double expected = std::sin(2.0 * 3.14159265358979323846 * 1000.0 *
                                         static_cast<double>(frame) /
                                         static_cast<double>(kSampleRate)) * 0.5;
        const double quantised = std::round(expected * 32767.0) / 32768.0;
        EXPECT_NEAR(rendered[frame * 2], quantised, 1e-5);
    }
}

// ---------------------------------------------------------------------------
// Click-free parameter changes (MIXER-006)
// ---------------------------------------------------------------------------

TEST(Smoothing, FaderStepProducesNoClick) {
    const std::string path = write_dc_wav("smoothing_fader.wav", 1.0f);

    static phairdj::Deck deck;
    make_playing_deck(deck, path);

    // Close the fader and let the 10 ms ramp settle (2048 frames ≈ 46 ms).
    const uint32_t settle_frames = 2048;
    deck.set_gain(0.0f);
    const std::vector<float> closed = render_deck(deck, settle_frames);
    ASSERT_EQ(closed.size(), settle_frames * 2);
    EXPECT_LT(std::fabs(closed[(settle_frames - 1) * 2]), 0.02);

    // Open the fader again and measure the discontinuity of the ramp.
    deck.set_gain(1.0f);
    const std::vector<float> opened = render_deck(deck, settle_frames);
    ASSERT_EQ(opened.size(), settle_frames * 2);
    EXPECT_LE(max_step(opened, 0, settle_frames), 0.01);
    EXPECT_GT(opened[(settle_frames - 1) * 2], 0.9f);
}

TEST(Smoothing, MasterGainStepProducesNoClick) {
    const std::string path = write_dc_wav("smoothing_master.wav", 0.5f);

    static phairdj::Deck deck_a;
    static phairdj::Deck deck_b;
    make_playing_deck(deck_a, path);
    std::array<phairdj::Deck*, 2> decks = {&deck_a, &deck_b};
    phairdj::Mixer mixer(decks);
    mixer.configure(kSampleRate, phairdj::defaults::SMOOTHING_MS);
    mixer.set_crossfader(0.0f);

    // Let the crossfader settle to Deck A before measuring.
    std::vector<float> settle(2048 * 2, 0.0f);
    mixer.process_block(settle.data(), 2048);

    std::vector<float> block(kRenderChunk * 2, 0.0f);
    mixer.process_block(block.data(), kRenderChunk);
    EXPECT_NEAR(block[0], 0.5f, 0.02);

    // Close the master gain and measure the ramp.
    mixer.set_master_gain(0.0f);
    std::vector<float> ramp(kRenderChunk * 2, 0.0f);
    mixer.process_block(ramp.data(), kRenderChunk);
    EXPECT_LE(max_step(ramp, 0, kRenderChunk), 0.01);
    EXPECT_LT(std::fabs(ramp[(kRenderChunk - 1) * 2]), 0.05f);
}

TEST(Smoothing, CrossfaderStepProducesNoClick) {
    const std::string path = write_dc_wav("smoothing_crossfader.wav", 0.5f);

    static phairdj::Deck deck_a;
    static phairdj::Deck deck_b;
    make_playing_deck(deck_a, path);
    make_playing_deck(deck_b, path);
    std::array<phairdj::Deck*, 2> decks = {&deck_a, &deck_b};
    phairdj::Mixer mixer(decks);
    mixer.configure(kSampleRate, phairdj::defaults::SMOOTHING_MS);
    mixer.set_crossfader(0.0f);

    // Let the crossfader settle to Deck A before measuring.
    std::vector<float> settle(2048 * 2, 0.0f);
    mixer.process_block(settle.data(), 2048);

    std::vector<float> block(kRenderChunk * 2, 0.0f);
    mixer.process_block(block.data(), kRenderChunk);
    EXPECT_NEAR(block[0], 0.5f, 0.02);

    // Move the crossfader to the other deck: the blend must not click.
    mixer.set_crossfader(1.0f);
    std::vector<float> travel(kRenderChunk * 2, 0.0f);
    mixer.process_block(travel.data(), kRenderChunk);
    EXPECT_LE(max_step(travel, 0, kRenderChunk), 0.02);
}
