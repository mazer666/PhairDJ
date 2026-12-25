// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * loop_region_test.cpp — The read-back of the loop region of a deck.
 *
 * Covered behaviour:
 *   - a deck without a loop reports no region
 *   - an enabled loop is read back with its in-point and its out-point
 *   - the region disappears when the loop is removed
 *   - the region disappears when the loop is released with `enabled = 0`
 *   - an invalid deck index and a null output pointer report no region
 *
 * The tests drive the public C ABI, so they cover the contract the Rust
 * facade relies on.  They need no audio device and no material: the loop
 * region of a deck is a property of the deck, not of the audio it plays.
 */

#include "phairdj_engine.h"

#include "mixer_test_support.hpp"

#include <gtest/gtest.h>

#include <cstdint>

namespace {

/** In-point of the test region. */
constexpr uint64_t kLoopStart = 1024;

/** Out-point of the test region. */
constexpr uint64_t kLoopEnd = 4096;

/** A second region, used to prove that the read-back follows the deck. */
constexpr uint64_t kOtherLoopStart = 8192;
constexpr uint64_t kOtherLoopEnd = 16384;

/** The region of a deck, as the C ABI reports it. */
struct LoopRegion {
    bool active{false};
    uint64_t start{0};
    uint64_t end{0};
};

/**
 * Read the loop region of a deck through the C ABI.
 *
 * The out parameters are reset before the call, so a call that reports no
 * region leaves them at zero — the same state a caller would see.
 */
LoopRegion read_loop(PhairdjEngine* engine, uint32_t deck_index) {
    LoopRegion region;
    region.active = phairdj_engine_get_loop(engine, deck_index, &region.start, &region.end);
    return region;
}

} // namespace

// ---------------------------------------------------------------------------
// The API
// ---------------------------------------------------------------------------

TEST(LoopRegion, a_deck_without_a_loop_reports_no_region) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    for (uint32_t deck = 0; deck < 2; ++deck) {
        const LoopRegion region = read_loop(engine, deck);
        EXPECT_FALSE(region.active);
        EXPECT_EQ(region.start, 0u);
        EXPECT_EQ(region.end, 0u);
    }

    phairdj_engine_destroy(engine);
}

TEST(LoopRegion, an_enabled_loop_is_read_back) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    ASSERT_EQ(phairdj_engine_set_loop(engine, 0, kLoopStart, kLoopEnd, 1),
              PhairdjResult_Ok);

    const LoopRegion region = read_loop(engine, 0);
    EXPECT_TRUE(region.active);
    EXPECT_EQ(region.start, kLoopStart);
    EXPECT_EQ(region.end, kLoopEnd);

    phairdj_engine_destroy(engine);
}

TEST(LoopRegion, the_two_decks_hold_their_own_region) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    ASSERT_EQ(phairdj_engine_set_loop(engine, 0, kLoopStart, kLoopEnd, 1),
              PhairdjResult_Ok);

    const LoopRegion first  = read_loop(engine, 0);
    const LoopRegion second = read_loop(engine, 1);
    EXPECT_TRUE(first.active);
    EXPECT_FALSE(second.active);

    // The second deck gets its own region.
    ASSERT_EQ(phairdj_engine_set_loop(engine, 1, kOtherLoopStart, kOtherLoopEnd, 1),
              PhairdjResult_Ok);

    const LoopRegion first_after  = read_loop(engine, 0);
    const LoopRegion second_after = read_loop(engine, 1);
    EXPECT_EQ(first_after.start, kLoopStart);
    EXPECT_EQ(first_after.end, kLoopEnd);
    EXPECT_EQ(second_after.start, kOtherLoopStart);
    EXPECT_EQ(second_after.end, kOtherLoopEnd);

    phairdj_engine_destroy(engine);
}

TEST(LoopRegion, removing_the_loop_removes_the_region) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    ASSERT_EQ(phairdj_engine_set_loop(engine, 0, kLoopStart, kLoopEnd, 1),
              PhairdjResult_Ok);
    ASSERT_TRUE(read_loop(engine, 0).active);

    ASSERT_EQ(phairdj_engine_clear_loop(engine, 0), PhairdjResult_Ok);

    const LoopRegion region = read_loop(engine, 0);
    EXPECT_FALSE(region.active);
    EXPECT_EQ(region.start, 0u);
    EXPECT_EQ(region.end, 0u);

    phairdj_engine_destroy(engine);
}

TEST(LoopRegion, releasing_the_loop_removes_the_region) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    ASSERT_EQ(phairdj_engine_set_loop(engine, 0, kLoopStart, kLoopEnd, 1),
              PhairdjResult_Ok);
    ASSERT_TRUE(read_loop(engine, 0).active);

    // The same region, but released: the deck keeps the frames and drops
    // the loop.
    ASSERT_EQ(phairdj_engine_set_loop(engine, 0, kLoopStart, kLoopEnd, 0),
              PhairdjResult_Ok);

    const LoopRegion region = read_loop(engine, 0);
    EXPECT_FALSE(region.active);
    EXPECT_EQ(region.start, 0u);
    EXPECT_EQ(region.end, 0u);

    phairdj_engine_destroy(engine);
}

TEST(LoopRegion, an_invalid_deck_index_reports_no_region) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    uint64_t start = 0;
    uint64_t end   = 0;
    EXPECT_FALSE(phairdj_engine_get_loop(engine, 9, &start, &end));

    // The out parameters stay untouched.
    EXPECT_EQ(start, 0u);
    EXPECT_EQ(end, 0u);

    phairdj_engine_destroy(engine);
}

TEST(LoopRegion, a_null_output_pointer_reports_no_region) {
    PhairdjEngine* engine = make_engine();
    ASSERT_NE(engine, nullptr);

    uint64_t start = 0;
    uint64_t end   = 0;
    EXPECT_FALSE(phairdj_engine_get_loop(engine, 0, nullptr, &end));
    EXPECT_FALSE(phairdj_engine_get_loop(engine, 0, &start, nullptr));

    phairdj_engine_destroy(engine);
}
