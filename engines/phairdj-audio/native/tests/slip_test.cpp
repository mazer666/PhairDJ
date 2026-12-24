// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * slip_test.cpp — The slip mode of a deck (slip loop and beat-roll).
 *
 * Covered behaviour:
 *   - the hidden playhead advances with the material while the slip mode is
 *     engaged, even when the deck repeats a tight loop
 *   - leaving the loop snaps the real playhead to the hidden playhead
 *   - releasing the slip mode snaps the real playhead to the hidden playhead
 *   - the hidden playhead is clamped to the track
 *   - the C ABI exposes the slip mode and ignores an invalid deck index
 *
 * The deck is driven directly, so the tests need no audio device.  The
 * blocks are paced like the audio callback does it: the producer refills the
 * ring buffers on its own schedule, and a test that renders faster than
 * real time would drain the loop region faster than it is refilled.
 */

#include "phairdj_engine.h"

#include "deck.hpp"

#include <gtest/gtest.h>

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <string>
#include <thread>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/** Length of the test track (2 s at 44.1 kHz). */
constexpr uint32_t kTrackFrames = 2 * kSampleRate;

/** Length of the tight loop region (0.1 s). */
constexpr uint32_t kLoopFrames = kSampleRate / 10;

/** Frames the test renders per block. */
constexpr uint32_t kBlockFrames = 256;

/** Pause between two blocks — the producer needs its own schedule. */
constexpr std::chrono::milliseconds kBlockPause{5};

/**
 * Write a 16-bit stereo WAV file that holds a constant level.
 *
 * A constant signal keeps the test independent of the material: only the
 * positions matter here.
 */
std::string write_dc_wav(const std::string& name) {
    const std::filesystem::path path =
        std::filesystem::temp_directory_path() / "phairdj_native_tests" / name;
    std::filesystem::create_directories(path.parent_path());

    std::ofstream out(path, std::ios::binary);
    if (!out) return {};

    auto put_u32 = [&out](uint32_t value) {
        const unsigned char bytes[4] = {
            static_cast<unsigned char>(value & 0xFFu),
            static_cast<unsigned char>((value >> 8) & 0xFFu),
            static_cast<unsigned char>((value >> 16) & 0xFFu),
            static_cast<unsigned char>((value >> 24) & 0xFFu)};
        out.write(reinterpret_cast<const char*>(bytes), 4);
    };
    auto put_u16 = [&out](uint16_t value) {
        const unsigned char bytes[2] = {
            static_cast<unsigned char>(value & 0xFFu),
            static_cast<unsigned char>((value >> 8) & 0xFFu)};
        out.write(reinterpret_cast<const char*>(bytes), 2);
    };

    const uint32_t data_bytes = kTrackFrames * 2 * sizeof(uint16_t);

    out.write("RIFF", 4);
    put_u32(36u + data_bytes);
    out.write("WAVE", 4);
    out.write("fmt ", 4);
    put_u32(16u);
    put_u16(1u);                                    // PCM
    put_u16(2u);                                    // stereo
    put_u32(kSampleRate);
    put_u32(kSampleRate * 2u * 2u);                 // byte rate
    put_u16(4u);                                    // block align
    put_u16(16u);                                   // bits per sample
    out.write("data", 4);
    put_u32(data_bytes);

    for (uint32_t frame = 0; frame < kTrackFrames; ++frame) {
        put_u16(8000);
        put_u16(8000);
    }
    out.close();
    return path.string();
}

/** Render one block of a deck. */
uint32_t render(phairdj::Deck& deck, uint32_t frames = kBlockFrames) {
    std::vector<float> block(frames * 2, 0.0f);
    return deck.mix_into(block.data(), frames);
}

/** Render `blocks` blocks, paced like the audio callback does it. */
void render_paced(phairdj::Deck& deck, int blocks) {
    for (int block = 0; block < blocks; ++block) {
        render(deck);
        std::this_thread::sleep_for(kBlockPause);
    }
}

/** A deck that plays the test track and is ready to be rendered. */
void prepare(phairdj::Deck& deck, const std::string& path) {
    ASSERT_TRUE(deck.load(path, kSampleRate));
    deck.play();
    ASSERT_TRUE(deck.wait_until_buffered(kBlockFrames * 4, 5000));
}

/**
 * Anchor the deck at the in-point of the loop region.
 *
 * The seek to the in-point is executed by the prefetch thread, so the test
 * waits for it.
 */
void anchor_at_loop_start(phairdj::Deck& deck) {
    for (int attempt = 0; attempt < 500; ++attempt) {
        if (deck.position() == 0) break;
        std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }
    ASSERT_TRUE(deck.wait_until_buffered(kBlockFrames * 4, 5000));
}

/** Create an engine for the C ABI tests. */
PhairdjEngine* make_engine() {
    PhairdjEngineConfig cfg{kSampleRate, 128, 2};
    return phairdj_engine_create(&cfg);
}

} // namespace

// ---------------------------------------------------------------------------
// The hidden playhead advances while the deck repeats a tight loop
// ---------------------------------------------------------------------------

TEST(Slip, TheHiddenPlayheadAdvancesDuringATightLoop) {
    const std::string path = write_dc_wav("slip_tight_loop.wav");

    phairdj::Deck deck;
    prepare(deck, path);

    // The loop repeats the first tenth of the track.
    ASSERT_TRUE(deck.set_loop(0, kLoopFrames, true));
    anchor_at_loop_start(deck);

    // The slip mode starts at the current playhead.
    deck.set_slip(true);
    render(deck);
    ASSERT_EQ(deck.slip_frame(), deck.position());

    // Render long enough for the loop to repeat a few times.
    render_paced(deck, 40);

    // The real playhead stays inside the loop region, ...
    EXPECT_LT(deck.position(), kLoopFrames);
    // ... the hidden playhead has moved on: it is where the track would be
    // if the deck had never left the straight path.
    EXPECT_GT(deck.slip_frame(), kLoopFrames);
    EXPECT_TRUE(deck.slip_enabled());
}

TEST(Slip, TheHiddenPlayheadFollowsTheMaterial) {
    const std::string path = write_dc_wav("slip_follows.wav");

    phairdj::Deck deck;
    prepare(deck, path);

    deck.set_slip(true);
    render(deck);
    ASSERT_EQ(deck.slip_frame(), deck.position());

    const uint64_t after_one_block = deck.slip_frame();
    EXPECT_GT(after_one_block, 0u);

    render(deck);
    // The hidden playhead advances with the material.
    EXPECT_GT(deck.slip_frame(), after_one_block);
    // The real playhead is at the same place: without a loop the two agree.
    EXPECT_EQ(deck.slip_frame(), deck.position());
}

// ---------------------------------------------------------------------------
// Leaving the loop snaps the playhead to the hidden playhead
// ---------------------------------------------------------------------------

TEST(Slip, LeavingTheLoopSnapsThePlayheadToTheHiddenPlayhead) {
    const std::string path = write_dc_wav("slip_loop_exit.wav");

    phairdj::Deck deck;
    prepare(deck, path);

    ASSERT_TRUE(deck.set_loop(0, kLoopFrames, true));
    anchor_at_loop_start(deck);

    deck.set_slip(true);
    render_paced(deck, 20);

    const uint64_t hidden = deck.slip_frame();
    ASSERT_GT(hidden, kLoopFrames);
    // The real playhead is still inside the loop region.
    ASSERT_LT(deck.position(), kLoopFrames);

    // The loop is left: the playhead snaps to the hidden playhead.
    deck.clear_loop();
    render(deck);

    EXPECT_FALSE(deck.loop_enabled());
    // The playhead left the loop region and sits on the hidden playhead.
    EXPECT_GT(deck.position(), kLoopFrames);
    EXPECT_EQ(deck.position(), deck.slip_frame());
}

TEST(Slip, ReleasingTheSlipModeSnapsThePlayhead) {
    const std::string path = write_dc_wav("slip_release.wav");

    phairdj::Deck deck;
    prepare(deck, path);

    ASSERT_TRUE(deck.set_loop(0, kLoopFrames, true));
    anchor_at_loop_start(deck);

    deck.set_slip(true);
    render_paced(deck, 20);

    const uint64_t hidden = deck.slip_frame();
    ASSERT_GT(hidden, kLoopFrames);
    // The real playhead is still inside the loop region.
    ASSERT_LT(deck.position(), kLoopFrames);

    // The slip mode is released: the playhead snaps to the hidden playhead.
    deck.set_slip(false);
    render(deck);

    EXPECT_FALSE(deck.slip_enabled());
    // The playhead left the loop region and sits on the hidden playhead.
    EXPECT_GT(deck.position(), kLoopFrames);
    EXPECT_EQ(deck.position(), deck.slip_frame());
    // The jump landed on the hidden playhead (it moves on with the
    // material, so a block of tolerance is allowed).
    EXPECT_NEAR(deck.position(), hidden, kBlockFrames * 4);
}

TEST(Slip, TheHiddenPlayheadIsClampedToTheTrack) {
    const std::string path = write_dc_wav("slip_clamp.wav");

    phairdj::Deck deck;
    prepare(deck, path);

    // The hidden playhead never points behind the end of the file.
    deck.set_slip(true);
    render_paced(deck, 60);

    EXPECT_LE(deck.slip_frame(), kTrackFrames);
    EXPECT_LE(deck.position(), kTrackFrames);
}

// ---------------------------------------------------------------------------
// C ABI
// ---------------------------------------------------------------------------

TEST(Slip, TheAbiExposesTheSlipMode) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    // The slip mode is off by default.
    EXPECT_FALSE(phairdj_engine_get_slip(engine, 0));
    EXPECT_FALSE(phairdj_engine_get_slip(engine, 1));

    phairdj_engine_set_slip(engine, 0, true);
    EXPECT_TRUE(phairdj_engine_get_slip(engine, 0));
    // The two decks are independent.
    EXPECT_FALSE(phairdj_engine_get_slip(engine, 1));

    phairdj_engine_set_slip(engine, 0, false);
    EXPECT_FALSE(phairdj_engine_get_slip(engine, 0));

    // The hidden playhead of a deck without a file is 0.
    EXPECT_EQ(phairdj_engine_get_slip_frame(engine, 0), 0u);

    // An invalid deck index is ignored.
    phairdj_engine_set_slip(engine, 7, true);
    EXPECT_FALSE(phairdj_engine_get_slip(engine, 7));
    EXPECT_EQ(phairdj_engine_get_slip_frame(engine, 7), 0u);

    // A null handle is ignored as well.
    phairdj_engine_set_slip(nullptr, 0, true);
    EXPECT_FALSE(phairdj_engine_get_slip(nullptr, 0));
    EXPECT_EQ(phairdj_engine_get_slip_frame(nullptr, 0), 0u);

    phairdj_engine_destroy(engine);
}
