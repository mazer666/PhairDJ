// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * cue_output_test.cpp — Tests for the second output stream of the headphone
 * cue bus (AUDIO-009, acceptance criterion 2) and for the split cue
 * (Wave 19A).
 *
 * Covered behaviour:
 *   - An engine without a cue device has no second output stream.
 *   - A cue device that does not exist makes the creation fail.
 *   - A cue device that is the device of the main output opens no second
 *     stream — a second stream would play the cue bus twice.
 *   - The cue bus travels from the master callback to the cue callback
 *     through the lock-free ring buffer of the mixer, and an underrun stays
 *     silent.
 *   - The split cue plays the cue bus on the left channel and the master
 *     bus on the right channel; releasing it restores the stereo blend.
 *
 * Whether a machine has an output device at all is not assumed: the tests
 * report it instead of pretending.
 */

#include "phairdj_engine.h"

#include "deck.hpp"
#include "mixer.hpp"
#include "mixer_test_support.hpp"
#include "preview.hpp"

#include <gtest/gtest.h>

#include <array>
#include <cmath>
#include <cstdint>
#include <memory>
#include <string>
#include <vector>

namespace {

/** The default configuration of the engine. */
PhairdjEngineConfig default_config() {
    PhairdjEngineConfig config;
    config.sample_rate   = 44100;
    config.buffer_size   = 128;
    config.channel_count = 2;
    return config;
}

/** Read the name of the output device at `index`, or an empty string. */
std::string device_name(uint32_t index) {
    char buffer[512] = {0};
    if (phairdj_engine_output_device_name(index, buffer, sizeof buffer) != PhairdjResult_Ok) {
        return {};
    }
    return std::string(buffer);
}

/** A mixer without decks — the cue bus is silent, but the chain runs. */
phairdj::Mixer silent_mixer() {
    return phairdj::Mixer(std::array<phairdj::Deck*, 2>{nullptr, nullptr});
}

// ---------------------------------------------------------------------------
// Helpers of the split cue
// ---------------------------------------------------------------------------

/** Frames the ramps need to settle. */
constexpr uint32_t kSettleFrames = 8192;

/** Frames of the measured block. */
constexpr uint32_t kBlockFrames = 1024;

/** Frames the mixer renders per call. */
constexpr uint32_t kMaxBlock = 4096;

/** A mixer that sums the given decks. */
std::unique_ptr<phairdj::Mixer> make_deck_mixer(phairdj::Deck* deck_a, phairdj::Deck* deck_b) {
    auto mixer = std::make_unique<phairdj::Mixer>(
        std::array<phairdj::Deck*, 2>{deck_a, deck_b});
    mixer->configure(kSampleRate, phairdj::defaults::SMOOTHING_MS);
    return mixer;
}

/** Render `frames` frames of the cue bus (the headphone output). */
std::vector<float> render_cue(phairdj::Mixer& mixer, uint32_t frames) {
    std::vector<float> block(static_cast<std::size_t>(frames) * 2, 0.0f);
    uint32_t done = 0;
    while (done < frames) {
        const uint32_t chunk = std::min(kMaxBlock, frames - done);
        mixer.process_cue_block(block.data() + static_cast<std::ptrdiff_t>(done) * 2, chunk);
        done += chunk;
    }
    return block;
}

/** The level of the left channel of a rendered block. */
double level_left(const std::vector<float>& block) {
    return std::fabs(static_cast<double>(block[0]));
}

/** The level of the right channel of a rendered block. */
double level_right(const std::vector<float>& block) {
    return std::fabs(static_cast<double>(block[1]));
}

} // namespace

// ---------------------------------------------------------------------------
// Creation
// ---------------------------------------------------------------------------

TEST(CueOutput, AnEngineWithoutACueDeviceHasNoCueOutput) {
    const auto config = default_config();

    PhairdjEngine* engine = phairdj_engine_create_with_devices(&config, nullptr, nullptr);
    ASSERT_NE(engine, nullptr);
    EXPECT_EQ(phairdj_engine_has_cue_output(engine), 0);
    phairdj_engine_destroy(engine);
}

TEST(CueOutput, AnEmptyCueDeviceNameOpensNoSecondStream) {
    const auto config = default_config();

    PhairdjEngine* engine = phairdj_engine_create_with_devices(&config, nullptr, "");
    ASSERT_NE(engine, nullptr);
    EXPECT_EQ(phairdj_engine_has_cue_output(engine), 0);
    phairdj_engine_destroy(engine);
}

TEST(CueOutput, CreateWithADeviceBehavesLikeCreateWithDevices) {
    const auto config = default_config();

    PhairdjEngine* engine = phairdj_engine_create_with_device(&config, nullptr);
    ASSERT_NE(engine, nullptr);
    EXPECT_EQ(phairdj_engine_has_cue_output(engine), 0);
    phairdj_engine_destroy(engine);
}

TEST(CueOutput, CreateWithoutAConfigurationFails) {
    EXPECT_EQ(phairdj_engine_create_with_devices(nullptr, nullptr, nullptr), nullptr);
}

TEST(CueOutput, AnUnknownCueDeviceFailsTheCreation) {
    const auto config = default_config();

    // A cue device that does not exist must not produce an engine: the
    // caller asked for the cue bus on that device and would otherwise get a
    // cue bus somewhere else.
    EXPECT_EQ(phairdj_engine_create_with_devices(&config, nullptr,
                                                 "__phairdj_no_such_cue_device__"),
              nullptr);
}

TEST(CueOutput, ACueDeviceThatIsTheOutputDeviceOpensNoSecondStream) {
    const uint32_t count = phairdj_engine_output_device_count();
    if (count == 0) {
        SUCCEED() << "no output device on this machine";
        return;
    }

    const std::string name = device_name(0);
    ASSERT_FALSE(name.empty());

    const auto config = default_config();
    PhairdjEngine* engine =
        phairdj_engine_create_with_devices(&config, name.c_str(), name.c_str());
    if (engine == nullptr) {
        // The device exists but could not be opened — for example because
        // another application holds it.  The contract is that no silent
        // engine is created in that case.
        SUCCEED() << "device exists but cannot be opened";
        return;
    }

    // One device plays one stream; the cue bus stays in the main output.
    EXPECT_EQ(phairdj_engine_has_cue_output(engine), 0);
    phairdj_engine_destroy(engine);
}

TEST(CueOutput, AKnownCueDeviceIsHandledWithoutCrashing) {
    const uint32_t count = phairdj_engine_output_device_count();
    if (count == 0) {
        SUCCEED() << "no output device on this machine";
        return;
    }

    const std::string name = device_name(0);
    ASSERT_FALSE(name.empty());

    const auto config = default_config();
    PhairdjEngine* engine =
        phairdj_engine_create_with_devices(&config, nullptr, name.c_str());
    if (engine == nullptr) {
        // The device exists but could not be opened as a second stream —
        // for example because the main output already holds it.
        SUCCEED() << "cue device exists but cannot be opened";
        return;
    }

    // The engine stays usable whatever the outcome of the second stream.
    EXPECT_GE(phairdj_engine_has_cue_output(engine), 0);
    EXPECT_EQ(phairdj_engine_is_loaded(engine, 0), 0);
    phairdj_engine_destroy(engine);
}

// ---------------------------------------------------------------------------
// The cue ring buffer
// ---------------------------------------------------------------------------

TEST(CueRing, TheCueBusTravelsThroughTheRingBuffer) {
    phairdj::Mixer mixer = silent_mixer();
    mixer.configure(44100.0, 10.0);

    const uint32_t frames = 256;
    std::vector<float> master(static_cast<std::size_t>(frames) * 2, 0.0f);
    mixer.process_block(master.data(), frames);

    // The master callback hands the cue bus of the render to the ring.
    mixer.push_cue_block(frames);

    // The cue callback takes it out again, unchanged.
    std::vector<float> popped(static_cast<std::size_t>(frames) * 2, 7.0f);
    const std::size_t got = mixer.pop_cue_block(popped.data(), frames);
    ASSERT_EQ(got, static_cast<std::size_t>(frames) * 2);

    const float* cue = mixer.cue_block();
    for (std::size_t i = 0; i < got; ++i) {
        EXPECT_FLOAT_EQ(popped[i], cue[i]);
    }
    EXPECT_EQ(mixer.cue_ring_frames(), 0u);
}

TEST(CueRing, AnEmptyRingBufferYieldsNoFrames) {
    phairdj::Mixer mixer = silent_mixer();

    std::vector<float> out(64, 7.0f);
    EXPECT_EQ(mixer.pop_cue_block(out.data(), 32), 0u);
}

TEST(CueRing, AnUnderrunLeavesTheRemainingFramesSilent) {
    phairdj::Mixer mixer = silent_mixer();
    mixer.configure(44100.0, 10.0);

    const uint32_t frames = 64;
    std::vector<float> master(static_cast<std::size_t>(frames) * 2, 0.0f);
    mixer.process_block(master.data(), frames);

    // Only half of the requested frames are in the ring buffer.
    mixer.push_cue_block(frames / 2);

    std::vector<float> out(static_cast<std::size_t>(frames) * 2, 7.0f);
    const std::size_t got = mixer.pop_cue_block(out.data(), frames);
    ASSERT_EQ(got, static_cast<std::size_t>(frames / 2) * 2);

    // The frames the ring buffer did not hold stay silent.
    for (std::size_t i = got; i < out.size(); ++i) {
        EXPECT_FLOAT_EQ(out[i], 0.0f);
    }
}

TEST(CueRing, AFullRingBufferDropsFramesInsteadOfBlocking) {
    phairdj::Mixer mixer = silent_mixer();
    mixer.configure(44100.0, 10.0);

    const uint32_t frames = 4096;
    std::vector<float> master(static_cast<std::size_t>(frames) * 2, 0.0f);

    // Fill the ring buffer to the brim and offer more than it can hold.
    mixer.process_block(master.data(), frames);
    mixer.push_cue_block(frames);
    mixer.push_cue_block(frames);
    mixer.push_cue_block(frames);

    EXPECT_EQ(mixer.cue_ring_frames(), phairdj::CUE_RING_FRAMES);

    // Everything the ring buffer holds comes out, and nothing more.
    std::vector<float> out(static_cast<std::size_t>(frames) * 2, 0.0f);
    std::size_t total = 0;
    while (total < static_cast<std::size_t>(phairdj::CUE_RING_FRAMES) * 2) {
        const std::size_t got = mixer.pop_cue_block(out.data(), frames);
        if (got == 0) break;
        total += got;
    }
    EXPECT_EQ(total, static_cast<std::size_t>(phairdj::CUE_RING_FRAMES) * 2);
    EXPECT_EQ(mixer.pop_cue_block(out.data(), frames), 0u);
}

// ---------------------------------------------------------------------------
// The split cue  (Wave 19A)
// ---------------------------------------------------------------------------
//
// The split cue separates the two monitor mixes instead of blending them:
// the cue bus (the cued decks and the library preview) plays on the left
// channel, the master bus on the right channel.
//
// The test uses two decks with different levels, so the two channels can be
// told apart:
//   - Deck A is cued and carries the level 0.5; the crossfader sits at its
//     Deck B end, so Deck A stays out of the master bus.
//   - Deck B is not cued and carries the level 0.25; it plays into the
//     master bus.

namespace {

/** Level of the cued deck. */
constexpr float kCueDeckLevel = 0.5f;

/** Level of the deck that plays into the master bus. */
constexpr float kMasterDeckLevel = 0.25f;

} // namespace

TEST(CueSplit, TheCueBusPlaysOnTheLeftAndTheMasterOnTheRight) {
    const std::string cue_path = write_dc_wav("cue_split_cue_deck.wav", kCueDeckLevel);
    const std::string master_path = write_dc_wav("cue_split_master_deck.wav", kMasterDeckLevel);

    static phairdj::Deck cue_deck;
    static phairdj::Deck master_deck;
    make_playing_deck(cue_deck, cue_path);
    make_playing_deck(master_deck, master_path);

    auto mixer = make_deck_mixer(&cue_deck, &master_deck);
    // The crossfader sits at its Deck B end: the master bus carries Deck B.
    mixer->set_crossfader(1.0f);
    mixer->set_cue_mix(0.0f);
    mixer->set_cue_gain(1.0f);
    mixer->set_deck_cue(0, true);
    mixer->set_deck_cue(1, false);

    // The split cue is released by default.
    EXPECT_FALSE(mixer->is_cue_split());

    // Let the ramps settle.
    render_cue(*mixer, kSettleFrames);

    mixer->set_cue_split(true);
    EXPECT_TRUE(mixer->is_cue_split());

    const std::vector<float> split = render_cue(*mixer, kBlockFrames);

    // The left channel carries the cue bus, the right channel the master.
    EXPECT_NEAR(level_left(split), kCueDeckLevel, 0.02);
    EXPECT_NEAR(level_right(split), kMasterDeckLevel, 0.02);
}

TEST(CueSplit, ReleasingTheSplitCueRestoresTheStereoBlend) {
    const std::string cue_path = write_dc_wav("cue_split_blend_cue_deck.wav", kCueDeckLevel);
    const std::string master_path = write_dc_wav("cue_split_blend_master_deck.wav", kMasterDeckLevel);

    static phairdj::Deck blend_cue_deck;
    static phairdj::Deck blend_master_deck;
    make_playing_deck(blend_cue_deck, cue_path);
    make_playing_deck(blend_master_deck, master_path);

    auto mixer = make_deck_mixer(&blend_cue_deck, &blend_master_deck);
    mixer->set_crossfader(1.0f);
    mixer->set_cue_mix(0.0f);
    mixer->set_cue_gain(1.0f);
    mixer->set_deck_cue(0, true);

    render_cue(*mixer, kSettleFrames);

    // The split cue separates the two mixes.
    mixer->set_cue_split(true);
    const std::vector<float> split = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(split), kCueDeckLevel, 0.02);
    EXPECT_NEAR(level_right(split), kMasterDeckLevel, 0.02);

    // Releasing it brings the cue bus back on both channels.
    mixer->set_cue_split(false);
    EXPECT_FALSE(mixer->is_cue_split());
    render_cue(*mixer, kSettleFrames);
    const std::vector<float> blend = render_cue(*mixer, kBlockFrames);
    EXPECT_NEAR(level_left(blend), kCueDeckLevel, 0.02);
    EXPECT_NEAR(level_right(blend), kCueDeckLevel, 0.02);
}

TEST(CueSplit, TheLibraryPreviewPlaysOnTheLeftChannel) {
    const std::string preview_path = write_dc_wav("cue_split_preview.wav", 0.3f);

    phairdj::PreviewPlayer preview(kSampleRate);
    ASSERT_TRUE(preview.start(preview_path));

    auto mixer = make_deck_mixer(nullptr, nullptr);
    mixer->set_preview(&preview);
    mixer->set_cue_gain(1.0f);
    mixer->set_cue_split(true);

    render_cue(*mixer, kSettleFrames);
    const std::vector<float> split = render_cue(*mixer, kBlockFrames);

    // The preview is part of the cue bus: it plays on the left channel.
    EXPECT_NEAR(level_left(split), 0.3, 0.02);
    // The master bus is empty, so the right channel stays silent.
    EXPECT_NEAR(level_right(split), 0.0, 1e-6);

    preview.stop();
}

TEST(CueSplit, TheAbiSwitchesTheSplitCue) {
    const auto config = default_config();
    PhairdjEngine* engine = phairdj_engine_create(&config);
    ASSERT_NE(engine, nullptr);

    // The split cue is released by default.
    EXPECT_EQ(phairdj_engine_is_cue_split(engine), 0);
    phairdj_engine_set_cue_split(engine, 1);
    EXPECT_EQ(phairdj_engine_is_cue_split(engine), 1);
    phairdj_engine_set_cue_split(engine, 0);
    EXPECT_EQ(phairdj_engine_is_cue_split(engine), 0);

    phairdj_engine_destroy(engine);
}

TEST(CueSplit, TheAbiRefusesANullEngine) {
    EXPECT_EQ(phairdj_engine_is_cue_split(nullptr), 0);
    phairdj_engine_set_cue_split(nullptr, 1);
    EXPECT_EQ(phairdj_engine_is_cue_split(nullptr), 0);
}
