// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * mixer_dsp_test.cpp — Tests for the mixer chain of the native engine.
 *
 * Covered requirements:
 *   MIXER-001  per-deck equaliser (gain, band kill)
 *   MIXER-002  channel filter (low-pass, high-pass, bypass)
 *   MIXER-003  crossfader (equal-power blend, click-free travel)
 *   MIXER-005  master gain and limiter
 *   MIXER-006  click-free parameter changes (fader, master, crossfader)
 *   MIXER-007  panic mute
 *   DECK-003   cue points
 *   DECK-004   loop region
 *   AC-M2-09   level meters reflect the real engine state
 *
 * The tests do not need an audio device: the engine renders offline through
 * phairdj_engine_render_block(), and the deck-level tests drive the deck
 * chain directly.
 */

#include "phairdj_engine.h"

#include "deck.hpp"
#include "deck_chain.hpp"
#include "mixer.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <functional>
#include <chrono>
#include <string>
#include <thread>
#include <memory>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/** Frames of the test signals (0.5 s at 44.1 kHz). */
constexpr uint32_t kTestFrames = 22050;

/** Frames skipped before a measurement, so the ramps have settled. */
constexpr uint32_t kSkipFrames = 5000;

/** Frames the ring buffer of a deck holds. */
constexpr uint32_t kRenderChunk = 4096;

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
 * Write a 16 bit stereo WAV file.
 *
 * `generator` fills the left and the right sample of every frame with a
 * value in the range -1.0 … 1.0.
 */
std::string write_wav(const std::string& name,
                      uint32_t frames,
                      const std::function<void(uint32_t, float&, float&)>& generator) {
    const std::filesystem::path path = test_directory() / name;
    std::ofstream out(path, std::ios::binary);
    if (!out) return {};

    const uint32_t data_bytes = frames * 2 * static_cast<uint32_t>(sizeof(int16_t));

    out.write("RIFF", 4);
    write_u32(out, 36u + data_bytes);
    out.write("WAVE", 4);
    out.write("fmt ", 4);
    write_u32(out, 16u);                       // chunk size
    write_u16(out, 1u);                        // PCM
    write_u16(out, 2u);                        // channels
    write_u32(out, kSampleRate);
    write_u32(out, kSampleRate * 2u * 2u);     // byte rate
    write_u16(out, 4u);                        // block align
    write_u16(out, 16u);                       // bits per sample
    out.write("data", 4);
    write_u32(out, data_bytes);

    for (uint32_t frame = 0; frame < frames; ++frame) {
        float left = 0.0f;
        float right = 0.0f;
        generator(frame, left, right);
        const auto l = static_cast<int16_t>(std::lround(
            std::clamp(left, -1.0f, 1.0f) * 32767.0f));
        const auto r = static_cast<int16_t>(std::lround(
            std::clamp(right, -1.0f, 1.0f) * 32767.0f));
        write_u16(out, static_cast<uint16_t>(l));
        write_u16(out, static_cast<uint16_t>(r));
    }
    out.close();
    return path.string();
}

/** A sine of the given frequency, written to both channels. */
std::string write_sine_wav(const std::string& name, double frequency_hz) {
    return write_wav(name, kTestFrames, [frequency_hz](uint32_t frame, float& l, float& r) {
        const double phase = 2.0 * 3.14159265358979323846 *
                             frequency_hz * static_cast<double>(frame) /
                             static_cast<double>(kSampleRate);
        l = static_cast<float>(0.5 * std::sin(phase));
        r = l;
    });
}

/** A constant signal, used for the click measurements. */
std::string write_dc_wav(const std::string& name, float level) {
    return write_wav(name, kTestFrames, [level](uint32_t, float& l, float& r) {
        l = level;
        r = level;
    });
}

/**
 * A ramp with a period of 4000 frames.
 *
 * The value identifies the position inside the file, so a looped playback
 * can be verified sample by sample.
 */
std::string write_ramp_wav(const std::string& name) {
    return write_wav(name, kTestFrames, [](uint32_t frame, float& l, float& r) {
        const int32_t value = static_cast<int32_t>((frame % 4000u) * 8u);
        l = static_cast<float>(value) / 32768.0f;
        r = l;
    });
}

/** The expected value of the ramp signal at the given frame. */
float ramp_value(uint32_t frame) {
    const int32_t value = static_cast<int32_t>((frame % 4000u) * 8u);
    return static_cast<float>(value) / 32768.0f;
}

// ---------------------------------------------------------------------------
// Measurement helpers
// ---------------------------------------------------------------------------

/** Root mean square of the left channel over a frame window. */
double rms(const std::vector<float>& buffer, uint32_t start_frame, uint32_t frames) {
    double sum = 0.0;
    for (uint32_t i = 0; i < frames; ++i) {
        const double v = buffer[(start_frame + i) * 2];
        sum += v * v;
    }
    return std::sqrt(sum / static_cast<double>(frames));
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

/**
 * Render `frames` frames from a deck.
 *
 * The whole test signal fits into the ring buffer of a deck, so the render
 * never starves and the result is reproducible.
 */
std::vector<float> render_deck(phairdj::Deck& deck, uint32_t frames) {
    std::vector<float> out(frames * 2, 0.0f);
    std::vector<float> chunk(kRenderChunk * 2, 0.0f);

    uint32_t done = 0;
    while (done < frames) {
        const uint32_t wanted = std::min(kRenderChunk, frames - done);
        std::fill(chunk.begin(), chunk.end(), 0.0f);
        const uint32_t got = deck.mix_into(chunk.data(), wanted);
        if (got == 0) break;
        std::copy(chunk.begin(), chunk.begin() + static_cast<std::ptrdiff_t>(got * 2),
                  out.begin() + static_cast<std::ptrdiff_t>(done * 2));
        done += got;
    }
    out.resize(static_cast<std::size_t>(done) * 2);
    return out;
}

/** A deck that plays the given file and is ready to be rendered. */
phairdj::Deck* make_playing_deck(phairdj::Deck& deck, const std::string& path) {
    EXPECT_TRUE(deck.load(path, kSampleRate));
    deck.play();
    EXPECT_TRUE(deck.wait_until_buffered(kTestFrames, 5000));
    return &deck;
}

/** Create an engine for the C ABI tests. */
PhairdjEngine* make_engine() {
    PhairdjEngineConfig cfg{kSampleRate, 128, 2};
    return phairdj_engine_create(&cfg);
}

/** Wait until the async prefetch thread delivers audio into render_block. */
void render_until_ready(PhairdjEngine* engine, std::vector<float>& block, uint32_t frames) {
    for (int attempt = 0; attempt < 100; ++attempt) {
        std::fill(block.begin(), block.end(), 0.0f);
        ASSERT_EQ(phairdj_engine_render_block(engine, block.data(), frames),
                  PhairdjResult_Ok);
        if (std::fabs(block[0]) > 0.01f) return;
        std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }
}

/**
 * Render until the level of the master output stops changing.
 *
 * The deck ramps its fader up when it starts playing, so the level of the
 * first audible block depends on how many frames the deck delivered in it.
 * A measurement therefore waits until the ramps have settled; otherwise the
 * result would depend on the timing of the prefetch thread.
 *
 * Returns the level of the last rendered block.
 */
float render_until_stable(PhairdjEngine* engine, std::vector<float>& block, uint32_t frames) {
    float previous = 0.0f;
    float current = 0.0f;
    for (int attempt = 0; attempt < 16; ++attempt) {
        std::fill(block.begin(), block.end(), 0.0f);
        EXPECT_EQ(phairdj_engine_render_block(engine, block.data(), frames),
                  PhairdjResult_Ok);
        current = std::fabs(block[0]);
        // Two consecutive blocks with the same level mean that the ramps
        // have settled.
        if (current > 0.0f && std::fabs(current - previous) < 0.005f) return current;
        previous = current;
    }
    return current;
}

} // namespace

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
