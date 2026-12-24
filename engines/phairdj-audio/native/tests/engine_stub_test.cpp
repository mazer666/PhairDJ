// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * engine_stub_test.cpp — Smoke tests for the engine C ABI.
 *
 * These tests verify the lifecycle and control plane of the engine.
 * They do NOT require a working audio device — the engine still creates
 * decks and accepts control calls when the backend can't open a device
 * (e.g. CI, container, or headless macOS runner).
 */

#include "phairdj_engine.h"

#include <gtest/gtest.h>

#include <atomic>
#include <thread>

namespace {

/// Create an engine with standard config for testing.
PhairdjEngine* make_engine() {
    PhairdjEngineConfig cfg{44100, 128, 2};
    return phairdj_engine_create(&cfg);
}

} // namespace

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

TEST(EngineLifecycle, CreateAndDestroy) {
    PhairdjEngine* e = make_engine();
    ASSERT_NE(e, nullptr);
    phairdj_engine_destroy(e);
}

TEST(EngineLifecycle, CreateWithNullConfigReturnsNull) {
    EXPECT_EQ(phairdj_engine_create(nullptr), nullptr);
}

TEST(EngineLifecycle, ConcurrentCreateAndDestroyDoesNotCrash) {
    // Two engines live and die at the same time.  The PortAudio lifecycle is
    // guarded by a reference count, so the parallel Pa_Initialize() and
    // Pa_Terminate() calls cannot tear the runtime down underneath a running
    // engine.
    constexpr int kIterations = 8;

    std::atomic<int> created{0};
    std::atomic<bool> failed{false};

    auto worker = [&]() {
        for (int i = 0; i < kIterations; ++i) {
            PhairdjEngine* e = make_engine();
            if (!e) {
                failed.store(true);
                return;
            }
            created.fetch_add(1);
            phairdj_engine_destroy(e);
        }
    };

    std::thread first(worker);
    std::thread second(worker);
    first.join();
    second.join();

    EXPECT_FALSE(failed.load());
    EXPECT_EQ(created.load(), 2 * kIterations);
}

// ---------------------------------------------------------------------------
// Deck control
// ---------------------------------------------------------------------------

TEST(DeckControl, NoFileLoadedInitially) {
    PhairdjEngine* e = make_engine();
    EXPECT_EQ(phairdj_engine_is_loaded(e, 0), 0);
    EXPECT_EQ(phairdj_engine_is_loaded(e, 1), 0);
    phairdj_engine_destroy(e);
}

TEST(DeckControl, PlayPauseOnEmptyDeckIsNoOp) {
    // No file loaded — playing toggles the state but produces no audio.
    PhairdjEngine* e = make_engine();
    EXPECT_EQ(phairdj_engine_play(e, 0), PhairdjResult_Ok);
    EXPECT_EQ(phairdj_engine_pause(e, 0), PhairdjResult_Ok);
    phairdj_engine_destroy(e);
}

TEST(DeckControl, InvalidDeckIndexReturnsError) {
    PhairdjEngine* e = make_engine();
    EXPECT_EQ(phairdj_engine_play(e, 99), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_pause(e, 99), PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_load(e, 99, "/tmp/x.wav"), PhairdjResult_InvalidArg);
    phairdj_engine_destroy(e);
}

TEST(DeckControl, LoadNonexistentFileReturnsIo) {
    PhairdjEngine* e = make_engine();
    EXPECT_EQ(phairdj_engine_load(e, 0, "/this/file/does/not/exist.wav"),
              PhairdjResult_Io);
    phairdj_engine_destroy(e);
}

TEST(DeckControl, LoadWithNullPathReturnsInvalid) {
    PhairdjEngine* e = make_engine();
    EXPECT_EQ(phairdj_engine_load(e, 0, nullptr), PhairdjResult_InvalidArg);
    phairdj_engine_destroy(e);
}

// ---------------------------------------------------------------------------
// Mixer
// ---------------------------------------------------------------------------

TEST(Mixer, FaderAndCrossfaderAreNoOp) {
    PhairdjEngine* e = make_engine();
    phairdj_engine_set_fader(e, 0, 0.7f);
    phairdj_engine_set_fader(e, 1, 0.3f);
    phairdj_engine_set_crossfader(e, 0.4f);
    phairdj_engine_set_master_gain(e, 0.85f);
    phairdj_engine_destroy(e);
}

TEST(Mixer, SetStemGainAcceptsAllStems) {
    PhairdjEngine* e = make_engine();
    for (uint32_t s = 0; s < 4; ++s)
        phairdj_engine_set_stem_gain(e, 0, s, 0.5f);
    phairdj_engine_set_stem_gain(e, 0, 99, 0.5f);  // out-of-range, no crash
    phairdj_engine_destroy(e);
}

// ---------------------------------------------------------------------------
// BPM
// ---------------------------------------------------------------------------

TEST(Bpm, AnalyseRequiresValidArgs) {
    PhairdjEngine* e = make_engine();
    EXPECT_EQ(phairdj_engine_analyse_bpm(e, 0, nullptr, 0), PhairdjResult_InvalidArg);
    // No analysis yet → no tempo.  The engine never invents one.
    EXPECT_FLOAT_EQ(phairdj_engine_get_bpm(e, 0), 0.0f);
    phairdj_engine_destroy(e);
}

// ---------------------------------------------------------------------------
// Null-safety
// ---------------------------------------------------------------------------

TEST(NullSafety, AllFunctionsHandleNullEngine) {
    phairdj_engine_destroy(nullptr);
    phairdj_engine_play(nullptr, 0);
    phairdj_engine_pause(nullptr, 0);
    phairdj_engine_seek(nullptr, 0, 0);
    EXPECT_EQ(phairdj_engine_position(nullptr, 0), 0u);
    phairdj_engine_set_fader(nullptr, 0, 1.0f);
    phairdj_engine_set_crossfader(nullptr, 0.5f);
    phairdj_engine_set_master_gain(nullptr, 1.0f);
    phairdj_engine_set_stem_gain(nullptr, 0, 0, 1.0f);
    EXPECT_EQ(phairdj_engine_is_playing(nullptr, 0), 0);
    EXPECT_EQ(phairdj_engine_is_loaded(nullptr, 0), 0);
    EXPECT_EQ(phairdj_engine_is_running(nullptr), 0);
    EXPECT_FLOAT_EQ(phairdj_engine_get_bpm(nullptr, 0), 0.0f);
}
