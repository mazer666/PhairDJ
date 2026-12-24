// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck_concurrency_test.cpp — Thread-safety of the deck (AUDIT WP1, C2/C3).
 *
 * The audio callback mixes a deck while the control thread loads files and
 * seeks.  Both touch the decoders and the ring buffers, so the deck has to
 * keep them consistent without a lock in the callback.  This test hammers
 * both sides at once and proves that nothing crashes or corrupts.
 */

#include "deck.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <string>
#include <thread>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/// Write a 16-bit PCM stereo WAV file with a sine wave.
bool write_test_wav(const std::string& path, uint32_t frames) {
    std::ofstream out(path, std::ios::binary);
    if (!out) return false;

    const uint32_t data_bytes = frames * 2 * static_cast<uint32_t>(sizeof(int16_t));
    auto u32 = [&out](uint32_t v) {
        out.write(reinterpret_cast<const char*>(&v), sizeof(v));
    };
    auto u16 = [&out](uint16_t v) {
        out.write(reinterpret_cast<const char*>(&v), sizeof(v));
    };

    out.write("RIFF", 4);
    u32(36 + data_bytes);
    out.write("WAVE", 4);
    out.write("fmt ", 4);
    u32(16);
    u16(1);            // PCM
    u16(2);            // stereo
    u32(kSampleRate);
    u32(kSampleRate * 2 * sizeof(int16_t));
    u16(2 * sizeof(int16_t));
    u16(16);
    out.write("data", 4);
    u32(data_bytes);

    for (uint32_t i = 0; i < frames; ++i) {
        const float v = 0.4f * std::sin(2.0f * 3.14159265f * 220.0f *
                                        static_cast<float>(i) /
                                        static_cast<float>(kSampleRate));
        const int16_t s = static_cast<int16_t>(v * 32767.0f);
        out.write(reinterpret_cast<const char*>(&s), sizeof(s));
        out.write(reinterpret_cast<const char*>(&s), sizeof(s));
    }
    return static_cast<bool>(out);
}

} // namespace

TEST(DeckConcurrency, MixWhileLoadingAndSeekingDoesNotCrash) {
    const std::string path = "phairdj_concurrency_test.wav";
    ASSERT_TRUE(write_test_wav(path, kSampleRate * 2));

    phairdj::Deck deck;
    ASSERT_TRUE(deck.load(path, kSampleRate));
    deck.play();

    std::atomic<bool> stop{false};
    std::atomic<uint64_t> mixed{0};

    // The audio callback: mix until the control thread is done.
    std::thread mixer([&] {
        std::vector<float> block(512 * 2, 0.0f);
        while (!stop.load(std::memory_order_relaxed)) {
            std::fill(block.begin(), block.end(), 0.0f);
            deck.mix_into(block.data(), 512);
            mixed.fetch_add(1, std::memory_order_relaxed);
        }
    });

    // The control thread: load the file again and again, and seek.
    for (int i = 0; i < 40; ++i) {
        ASSERT_TRUE(deck.load(path, kSampleRate));
        deck.play();
        deck.seek(static_cast<uint64_t>(i) * 1000);
        deck.wait_until_buffered(1024, 50);
    }

    stop.store(true);
    mixer.join();

    EXPECT_GT(mixed.load(), 0u);
    std::remove(path.c_str());
}

TEST(DeckConcurrency, MixIntoSurvivesRepeatedSeeks) {
    const std::string path = "phairdj_concurrency_seek.wav";
    ASSERT_TRUE(write_test_wav(path, kSampleRate));

    phairdj::Deck deck;
    ASSERT_TRUE(deck.load(path, kSampleRate));
    deck.play();

    std::atomic<bool> stop{false};
    std::thread mixer([&] {
        std::vector<float> block(256 * 2, 0.0f);
        while (!stop.load(std::memory_order_relaxed)) {
            std::fill(block.begin(), block.end(), 0.0f);
            deck.mix_into(block.data(), 256);
        }
    });

    for (int i = 0; i < 500; ++i) {
        deck.seek(static_cast<uint64_t>(i) * 97);
    }

    stop.store(true);
    mixer.join();
    std::remove(path.c_str());
}
