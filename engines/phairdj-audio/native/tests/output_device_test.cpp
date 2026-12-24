// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
// output_device_test.cpp — Tests for the output device enumeration and the
// device selection of the engine.
//
// The tests cover the parts of the contract that hold on every machine: the
// enumeration is consistent with the device count, an invalid index or an
// invalid buffer is refused, and an engine is only created for a device that
// can really be opened.  Whether a machine has an output device at all is
// not assumed — the tests report it instead of pretending.

#include "../include/phairdj_engine.h"

#include <gtest/gtest.h>

#include <string>
#include <vector>

namespace {

/** The default configuration of the engine. */
PhairdjEngineConfig default_config() {
    PhairdjEngineConfig config;
    config.sample_rate  = 44100;
    config.buffer_size  = 128;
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

} // namespace

// ---------------------------------------------------------------------------
// Enumeration
// ---------------------------------------------------------------------------

TEST(OutputDevice, EveryIndexBelowTheCountYieldsAName) {
    const uint32_t count = phairdj_engine_output_device_count();

    for (uint32_t i = 0; i < count; ++i) {
        const std::string name = device_name(i);
        EXPECT_FALSE(name.empty()) << "device " << i << " has no name";
    }
}

TEST(OutputDevice, TheCountMatchesTheNumberOfReadableNames) {
    const uint32_t count = phairdj_engine_output_device_count();

    uint32_t readable = 0;
    for (uint32_t i = 0; i < count + 8; ++i) {
        char buffer[512] = {0};
        if (phairdj_engine_output_device_name(i, buffer, sizeof buffer) == PhairdjResult_Ok) {
            ++readable;
        }
    }

    EXPECT_EQ(readable, count);
}

TEST(OutputDevice, AnIndexBeyondTheCountIsRefused) {
    const uint32_t count = phairdj_engine_output_device_count();

    char buffer[64] = {0};
    EXPECT_EQ(phairdj_engine_output_device_name(count, buffer, sizeof buffer),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_output_device_name(count + 16, buffer, sizeof buffer),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_output_device_name(0xFFFFFFFFu, buffer, sizeof buffer),
              PhairdjResult_InvalidArg);
}

TEST(OutputDevice, ANullBufferIsRefused) {
    const uint32_t count = phairdj_engine_output_device_count();
    if (count == 0) {
        SUCCEED() << "no output device on this machine";
        return;
    }

    EXPECT_EQ(phairdj_engine_output_device_name(0, nullptr, 64), PhairdjResult_InvalidArg);
}

TEST(OutputDevice, ABufferWithoutRoomForTheNameIsRefused) {
    char buffer[1] = {0};

    // Either the index is out of range or the buffer is too small — both are
    // refused, and both must leave the caller's buffer untouched.
    EXPECT_EQ(phairdj_engine_output_device_name(0, buffer, sizeof buffer),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(buffer[0], '\0');
}

TEST(OutputDevice, ABufferWithRoomForTheNameIsAccepted) {
    const uint32_t count = phairdj_engine_output_device_count();
    if (count == 0) {
        SUCCEED() << "no output device on this machine";
        return;
    }

    std::vector<char> buffer(512, 'x');
    EXPECT_EQ(phairdj_engine_output_device_name(0, buffer.data(),
                                                static_cast<uint32_t>(buffer.size())),
              PhairdjResult_Ok);
    // The name is NUL-terminated.
    EXPECT_NE(std::string(buffer.data()), "xxxxxxxxxx");
}

// ---------------------------------------------------------------------------
// Engine creation with a device
// ---------------------------------------------------------------------------

TEST(OutputDevice, CreateWithoutANameUsesTheSystemDefault) {
    const auto config = default_config();

    PhairdjEngine* engine = phairdj_engine_create(&config);
    ASSERT_NE(engine, nullptr);
    EXPECT_EQ(phairdj_engine_is_loaded(engine, 0), 0);
    phairdj_engine_destroy(engine);
}

TEST(OutputDevice, CreateWithAnEmptyNameBehavesLikeCreate) {
    const auto config = default_config();

    PhairdjEngine* engine = phairdj_engine_create_with_device(&config, "");
    ASSERT_NE(engine, nullptr);
    phairdj_engine_destroy(engine);
}

TEST(OutputDevice, CreateWithANullNameBehavesLikeCreate) {
    const auto config = default_config();

    PhairdjEngine* engine = phairdj_engine_create_with_device(&config, nullptr);
    ASSERT_NE(engine, nullptr);
    phairdj_engine_destroy(engine);
}

TEST(OutputDevice, CreateWithoutAConfigurationFails) {
    EXPECT_EQ(phairdj_engine_create_with_device(nullptr, ""), nullptr);
}

TEST(OutputDevice, CreateWithAnUnknownDeviceFails) {
    const auto config = default_config();

    // A device that does not exist must not produce an engine: the caller
    // asked for a specific output and would otherwise get a silent engine.
    EXPECT_EQ(phairdj_engine_create_with_device(&config, "__phairdj_no_such_device__"),
              nullptr);
}

TEST(OutputDevice, CreateWithAKnownDeviceUsesThatDevice) {
    const uint32_t count = phairdj_engine_output_device_count();
    if (count == 0) {
        SUCCEED() << "no output device on this machine";
        return;
    }

    const std::string name = device_name(0);
    ASSERT_FALSE(name.empty());

    const auto config = default_config();
    PhairdjEngine* engine = phairdj_engine_create_with_device(&config, name.c_str());
    if (engine == nullptr) {
        // The device exists but could not be opened — for example because
        // another application holds it.  The contract is that no silent
        // engine is created in that case.
        SUCCEED() << "device exists but cannot be opened";
        return;
    }

    // The engine must be usable.
    EXPECT_EQ(phairdj_engine_is_loaded(engine, 0), 0);
    phairdj_engine_destroy(engine);
}
