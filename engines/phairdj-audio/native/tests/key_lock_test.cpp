// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * key_lock_test.cpp — Key lock / master tempo of a deck (DECK-006).
 *
 * The test feeds a 1000 Hz sine into a deck and measures the frequency of
 * the rendered output by counting its zero crossings:
 *
 *   - key lock released: the deck plays vinyl-style, so a tempo ratio of
 *     1.25 raises the pitch to about 1250 Hz.
 *   - key lock engaged: the deck changes the tempo only, so the pitch
 *     stays at about 1000 Hz.
 *
 * The deck is driven directly (not through the engine), so the measurement
 * never depends on an audio device being present.
 */

#include "deck.hpp"
#include "phairdj_engine.h"

#include <gtest/gtest.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <string>
#include <vector>

namespace {

constexpr uint32_t SAMPLE_RATE = 44100;
constexpr double   SINE_HZ     = 1000.0;
constexpr double   TEMPO_RATIO = 1.25;

/** Write a 16-bit PCM mono WAV file with a sine wave. */
std::string write_sine_wav(const std::string& path, double frequency,
                           uint32_t sample_rate, double seconds) {
    const uint32_t frames = static_cast<uint32_t>(sample_rate * seconds);
    const uint32_t data_bytes = frames * 2;

    std::ofstream file(path, std::ios::binary);
    if (!file) return {};

    auto put_u32 = [&file](uint32_t value) {
        const unsigned char bytes[4] = {
            static_cast<unsigned char>(value & 0xFFu),
            static_cast<unsigned char>((value >> 8) & 0xFFu),
            static_cast<unsigned char>((value >> 16) & 0xFFu),
            static_cast<unsigned char>((value >> 24) & 0xFFu)};
        file.write(reinterpret_cast<const char*>(bytes), 4);
    };
    auto put_u16 = [&file](uint16_t value) {
        const unsigned char bytes[2] = {
            static_cast<unsigned char>(value & 0xFFu),
            static_cast<unsigned char>((value >> 8) & 0xFFu)};
        file.write(reinterpret_cast<const char*>(bytes), 2);
    };

    file.write("RIFF", 4);
    put_u32(36 + data_bytes);
    file.write("WAVE", 4);

    file.write("fmt ", 4);
    put_u32(16);                       // Size of the format chunk.
    put_u16(1);                        // PCM.
    put_u16(1);                        // Mono.
    put_u32(sample_rate);
    put_u32(sample_rate * 2);          // Byte rate.
    put_u16(2);                        // Block align.
    put_u16(16);                       // Bits per sample.

    file.write("data", 4);
    put_u32(data_bytes);

    const double two_pi_hz = 2.0 * 3.14159265358979323846 * frequency /
                             static_cast<double>(sample_rate);
    for (uint32_t i = 0; i < frames; ++i) {
        const double value = std::sin(two_pi_hz * static_cast<double>(i));
        const int16_t pcm = static_cast<int16_t>(value * 32000.0);
        put_u16(static_cast<uint16_t>(pcm));
    }

    return path;
}

/** Path of a scratch WAV file for a test. */
std::string scratch_file(const std::string& name) {
    return (std::filesystem::temp_directory_path() / name).string();
}

/**
 * Render `seconds` of a deck and return the left channel.
 *
 * The deck delivers fewer frames than requested while its buffers fill up,
 * so the loop simply asks again until it has enough material.
 */
std::vector<float> render_deck(phairdj::Deck& deck, double seconds,
                               uint32_t block = 256) {
    const std::size_t wanted = static_cast<std::size_t>(SAMPLE_RATE * seconds);
    std::vector<float> result;
    result.reserve(wanted);
    std::vector<float> buffer(block * 2, 0.0f);

    // The upper bound keeps a stalled deck from looping forever.
    for (int iteration = 0;
         iteration < 200000 && result.size() < wanted; ++iteration) {
        std::fill(buffer.begin(), buffer.end(), 0.0f);
        const uint32_t got = deck.mix_into(buffer.data(), block);
        for (uint32_t i = 0; i < got; ++i) {
            result.push_back(buffer[i * 2]);
        }
    }
    return result;
}

/**
 * Estimate the frequency of a signal by the distance of its zero crossings.
 *
 * The mean distance between two rising crossings is the period of the
 * signal; silent parts produce no crossings and therefore do not distort
 * the estimate.  The crossings are placed by interpolation, so the estimate
 * is far more accurate than the sample grid.
 */
double estimate_frequency(const std::vector<float>& samples, uint32_t sample_rate) {
    if (samples.size() < 4) return 0.0;

    float peak = 0.0f;
    for (float sample : samples) peak = std::max(peak, std::fabs(sample));
    const float threshold = peak * 0.02f;

    std::vector<double> crossings;
    bool above = samples[0] > 0.0f;
    for (std::size_t i = 1; i < samples.size(); ++i) {
        const bool now_above = samples[i] > 0.0f;
        if (now_above && !above) {
            const float a = samples[i - 1];
            const float b = samples[i];
            // A crossing out of silence is not a crossing of the signal.
            if (std::max(std::fabs(a), std::fabs(b)) >= threshold) {
                // Interpolate the exact position of the crossing.
                const double fraction = (a == b) ? 0.0
                    : static_cast<double>(-a) / static_cast<double>(b - a);
                crossings.push_back(static_cast<double>(i - 1) + fraction);
            }
        }
        above = now_above;
    }

    if (crossings.size() < 4) return 0.0;

    double total = 0.0;
    std::size_t count = 0;
    for (std::size_t i = 1; i < crossings.size(); ++i) {
        const double distance = crossings[i] - crossings[i - 1];
        if (distance > 1.0) {
            total += distance;
            ++count;
        }
    }
    if (count == 0) return 0.0;

    // The distance between two rising crossings is one period.
    return static_cast<double>(sample_rate) * static_cast<double>(count) / total;
}

/** Drop the first `seconds` of a rendered signal (the warm-up). */
std::vector<float> skip_leading(const std::vector<float>& samples, double seconds) {
    const std::size_t skip = static_cast<std::size_t>(SAMPLE_RATE * seconds);
    if (samples.size() <= skip) return {};
    return std::vector<float>(samples.begin() + static_cast<std::ptrdiff_t>(skip),
                              samples.end());
}

} // namespace

// ---------------------------------------------------------------------------
// The pitch behaviour of the two modes
// ---------------------------------------------------------------------------

TEST(KeyLock, ReleasedKeyLockRaisesThePitch) {
    const std::string path = scratch_file("phairdj_key_lock_off.wav");
    ASSERT_FALSE(write_sine_wav(path, SINE_HZ, SAMPLE_RATE, 3.0).empty());

    phairdj::Deck deck;
    ASSERT_TRUE(deck.load(path, SAMPLE_RATE));
    deck.play();
    deck.set_pitch(static_cast<float>(TEMPO_RATIO));
    deck.set_key_lock(false);

    const std::vector<float> samples = skip_leading(render_deck(deck, 1.5), 0.3);
    const double frequency = estimate_frequency(samples, SAMPLE_RATE);

    // Vinyl-style: the tempo change raises the pitch as well.
    EXPECT_NEAR(frequency, SINE_HZ * TEMPO_RATIO, 100.0);

    std::filesystem::remove(path);
}

TEST(KeyLock, EngagedKeyLockPreservesThePitch) {
    const std::string path = scratch_file("phairdj_key_lock_on.wav");
    ASSERT_FALSE(write_sine_wav(path, SINE_HZ, SAMPLE_RATE, 3.0).empty());

    phairdj::Deck deck;
    ASSERT_TRUE(deck.load(path, SAMPLE_RATE));
    deck.play();
    deck.set_pitch(static_cast<float>(TEMPO_RATIO));
    deck.set_key_lock(true);

    const std::vector<float> samples = skip_leading(render_deck(deck, 1.5), 0.3);
    const double frequency = estimate_frequency(samples, SAMPLE_RATE);

    // Master tempo: the tempo changes, the key stays where it was.
    EXPECT_NEAR(frequency, SINE_HZ, 50.0);

    std::filesystem::remove(path);
}

TEST(KeyLock, EngagedKeyLockKeepsTheTempo) {
    // The key-locked deck has to play the track faster: it consumes more
    // source material for the same number of output frames.
    const std::string path = scratch_file("phairdj_key_lock_tempo.wav");
    ASSERT_FALSE(write_sine_wav(path, SINE_HZ, SAMPLE_RATE, 3.0).empty());

    phairdj::Deck deck;
    ASSERT_TRUE(deck.load(path, SAMPLE_RATE));
    deck.play();
    deck.set_key_lock(true);
    deck.set_pitch(static_cast<float>(TEMPO_RATIO));

    phairdj::Deck reference;
    ASSERT_TRUE(reference.load(path, SAMPLE_RATE));
    reference.play();

    const std::vector<float> locked = skip_leading(render_deck(deck, 1.0), 0.3);
    const std::vector<float> plain = skip_leading(render_deck(reference, 1.0), 0.3);

    // Both decks rendered the same number of output frames, but the
    // key-locked one moved further into the track.
    EXPECT_EQ(locked.size(), plain.size());
    EXPECT_GT(deck.position(), reference.position());

    std::filesystem::remove(path);
}

// ---------------------------------------------------------------------------
// The control plane
// ---------------------------------------------------------------------------

TEST(KeyLock, ControlPlaneRejectsInvalidArguments) {
    EXPECT_EQ(phairdj_engine_set_key_lock(nullptr, 0, 1), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_is_key_lock(nullptr, 0), 0);

    PhairdjEngineConfig cfg{SAMPLE_RATE, 128, 2};
    PhairdjEngine* engine = phairdj_engine_create(&cfg);
    ASSERT_NE(engine, nullptr);

    EXPECT_EQ(phairdj_engine_set_key_lock(engine, 7, 1), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_is_key_lock(engine, 7), 0);

    EXPECT_EQ(phairdj_engine_set_key_lock(engine, 0, 1), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_is_key_lock(engine, 0), 1);
    EXPECT_EQ(phairdj_engine_set_key_lock(engine, 0, 0), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_is_key_lock(engine, 0), 0);

    phairdj_engine_destroy(engine);
}
