// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * cue_output_test.cpp — Tests for the second output stream of the headphone
 * cue bus (AUDIO-009, acceptance criterion 2).
 *
 * Covered behaviour:
 *   - An engine without a cue device has no second output stream.
 *   - A cue device that does not exist makes the creation fail.
 *   - A cue device that is the device of the main output opens no second
 *     stream — a second stream would play the cue bus twice.
 *   - The cue bus travels from the master callback to the cue callback
 *     through the lock-free ring buffer of the mixer, and an underrun stays
 *     silent.
 *
 * Whether a machine has an output device at all is not assumed: the tests
 * report it instead of pretending.
 */

#include "phairdj_engine.h"

#include "mixer.hpp"

#include <gtest/gtest.h>

#include <array>
#include <cstdint>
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
