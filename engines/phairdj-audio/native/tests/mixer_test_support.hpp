// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * mixer_test_support.hpp — Shared helpers of the mixer tests.
 *
 * The helpers build the test signals (16 bit stereo WAV files), render the
 * decks and the engine offline and measure the result.  They are shared by
 * mixer_dsp_test.cpp (the deck chain) and mixer_fx_test.cpp (the engine
 * level: master chain, meters, cue points, loop and the C ABI).
 *
 * Every helper is `inline`, so the header can be included by more than one
 * translation unit without a duplicate symbol.
 */

#pragma once

#include "phairdj_engine.h"

#include "deck.hpp"
#include "deck_chain.hpp"
#include "mixer.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <functional>
#include <chrono>
#include <string>
#include <thread>
#include <vector>

/** Sample rate of the test signals. */
inline constexpr uint32_t kSampleRate = 44100;

/** Frames of the test signals (0.5 s at 44.1 kHz). */
inline constexpr uint32_t kTestFrames = 22050;

/** Frames skipped before a measurement, so the ramps have settled. */
inline constexpr uint32_t kSkipFrames = 5000;

/** Frames the ring buffer of a deck holds. */
inline constexpr uint32_t kRenderChunk = 4096;

/** Directory the test files are written to. */
inline std::filesystem::path test_directory() {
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

inline void write_u16(std::ofstream& out, uint16_t value) {
    out.write(reinterpret_cast<const char*>(&value), sizeof(value));
}

inline void write_u32(std::ofstream& out, uint32_t value) {
    out.write(reinterpret_cast<const char*>(&value), sizeof(value));
}

/**
 * Write a 16 bit stereo WAV file.
 *
 * `generator` fills the left and the right sample of every frame with a
 * value in the range -1.0 … 1.0.
 */
inline std::string write_wav(const std::string& name,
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
inline std::string write_sine_wav(const std::string& name, double frequency_hz) {
    return write_wav(name, kTestFrames, [frequency_hz](uint32_t frame, float& l, float& r) {
        const double phase = 2.0 * 3.14159265358979323846 *
                             frequency_hz * static_cast<double>(frame) /
                             static_cast<double>(kSampleRate);
        l = static_cast<float>(0.5 * std::sin(phase));
        r = l;
    });
}

/** A constant signal, used for the click measurements. */
inline std::string write_dc_wav(const std::string& name, float level) {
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
inline std::string write_ramp_wav(const std::string& name) {
    return write_wav(name, kTestFrames, [](uint32_t frame, float& l, float& r) {
        const int32_t value = static_cast<int32_t>((frame % 4000u) * 8u);
        l = static_cast<float>(value) / 32768.0f;
        r = l;
    });
}

/** The expected value of the ramp signal at the given frame. */
inline float ramp_value(uint32_t frame) {
    const int32_t value = static_cast<int32_t>((frame % 4000u) * 8u);
    return static_cast<float>(value) / 32768.0f;
}

// ---------------------------------------------------------------------------
// Measurement helpers
// ---------------------------------------------------------------------------

/** Root mean square of the left channel over a frame window. */
inline double rms(const std::vector<float>& buffer, uint32_t start_frame, uint32_t frames) {
    double sum = 0.0;
    for (uint32_t i = 0; i < frames; ++i) {
        const double v = buffer[(start_frame + i) * 2];
        sum += v * v;
    }
    return std::sqrt(sum / static_cast<double>(frames));
}

/** Largest difference between two consecutive samples of the left channel. */
inline double max_step(const std::vector<float>& buffer, uint32_t start_frame, uint32_t frames) {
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
inline std::vector<float> render_deck(phairdj::Deck& deck, uint32_t frames) {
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
inline phairdj::Deck* make_playing_deck(phairdj::Deck& deck, const std::string& path) {
    EXPECT_TRUE(deck.load(path, kSampleRate));
    deck.play();
    EXPECT_TRUE(deck.wait_until_buffered(kTestFrames, 5000));
    return &deck;
}

/** Create an engine for the C ABI tests. */
inline PhairdjEngine* make_engine() {
    PhairdjEngineConfig cfg{kSampleRate, 128, 2};
    return phairdj_engine_create(&cfg);
}

/** Wait until the async prefetch thread delivers audio into render_block. */
inline void render_until_ready(PhairdjEngine* engine, std::vector<float>& block, uint32_t frames) {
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
inline float render_until_stable(PhairdjEngine* engine, std::vector<float>& block, uint32_t frames) {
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
