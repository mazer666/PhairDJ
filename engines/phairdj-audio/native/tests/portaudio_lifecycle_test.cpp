// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
// portaudio_lifecycle_test.cpp — Tests for the PortAudio lifecycle guard.
//
// The guard makes the global PortAudio state safe when several engines
// exist at the same time: every call into the library runs under one mutex.
// The tests below do not need an audio device — they exercise the reference
// counting, the failure paths and the concurrent access.

#include "portaudio_runtime.hpp"

#include <gtest/gtest.h>

#include <atomic>
#include <chrono>
#include <cstring>
#include <thread>
#include <vector>

namespace {

using phairdj::PortAudioRuntime;

/// Callback that writes silence — the tests do not listen to the output.
int silence_callback(const void* /*input*/,
                     void*        output,
                     unsigned long frames_per_buffer,
                     const PaStreamCallbackTimeInfo* /*time*/,
                     PaStreamCallbackFlags /*flags*/,
                     void* /*user_data*/) {
    std::memset(output, 0, static_cast<std::size_t>(frames_per_buffer) * 2 * sizeof(float));
    return paContinue;
}

/// A request for the system default output device.
PortAudioRuntime::OutputRequest default_request() {
    PortAudioRuntime::OutputRequest request;
    request.sample_rate = 44100;
    request.buffer_size = 128;
    request.callback    = &silence_callback;
    return request;
}

} // namespace

// ---------------------------------------------------------------------------
// Reference counting
// ---------------------------------------------------------------------------

TEST(PortAudioRuntime, OpenAndCloseBalanceTheRefcount) {
    auto& runtime = PortAudioRuntime::instance();
    const unsigned base = runtime.refcount();

    const auto handle = runtime.open_output(default_request());
    if (handle.ok()) {
        EXPECT_NE(handle.stream, nullptr);
        EXPECT_EQ(runtime.refcount(), base + 1);
        runtime.close_output(handle.stream);
    } else {
        // No output device here — the failed attempt must not leave a
        // reference behind.
        EXPECT_EQ(handle.stream, nullptr);
    }

    EXPECT_EQ(runtime.refcount(), base);
}

TEST(PortAudioRuntime, UnknownDeviceNameIsRefused) {
    auto& runtime = PortAudioRuntime::instance();
    const unsigned base = runtime.refcount();

    auto request = default_request();
    request.device_name = "no-such-audio-device-phairdj";

    const auto handle = runtime.open_output(request);
    EXPECT_EQ(handle.stage, PortAudioRuntime::Stage::DeviceNotFound);
    EXPECT_EQ(handle.stream, nullptr);
    EXPECT_EQ(runtime.refcount(), base);
}

// ---------------------------------------------------------------------------
// Concurrency
// ---------------------------------------------------------------------------

TEST(PortAudioRuntime, ConcurrentOpenAndCloseIsSafe) {
    auto& runtime = PortAudioRuntime::instance();
    const unsigned base = runtime.refcount();

    constexpr int kThreads = 2;
    constexpr int kIterations = 8;

    std::atomic<int> opened{0};
    std::vector<std::thread> workers;
    workers.reserve(kThreads);

    for (int t = 0; t < kThreads; ++t) {
        workers.emplace_back([&runtime, &opened]() {
            for (int i = 0; i < kIterations; ++i) {
                const auto handle = runtime.open_output(default_request());
                if (!handle.ok()) continue;  // no device on this machine
                opened.fetch_add(1);
                runtime.close_output(handle.stream);
            }
        });
    }

    for (auto& worker : workers) worker.join();

    EXPECT_EQ(runtime.refcount(), base);
    EXPECT_GE(opened.load(), 0);
}

TEST(PortAudioRuntime, OneStreamKeepsTheRuntimeAliveWhileOthersClose) {
    auto& runtime = PortAudioRuntime::instance();
    const unsigned base = runtime.refcount();

    const auto handle = runtime.open_output(default_request());
    if (!handle.ok()) {
        EXPECT_EQ(runtime.refcount(), base);
        return;
    }

    std::atomic<unsigned> observed{0};
    std::thread observer([&runtime, &observed]() {
        // The first stream keeps the runtime alive while the other thread
        // opens and closes its own stream.
        std::this_thread::sleep_for(std::chrono::milliseconds(50));
        observed.store(runtime.refcount());
    });

    std::thread other([&runtime]() {
        const auto second = runtime.open_output(default_request());
        if (second.ok()) runtime.close_output(second.stream);
    });

    observer.join();
    other.join();

    // The first stream's reference must have survived.
    EXPECT_GE(observed.load(), base + 1);

    runtime.close_output(handle.stream);
    EXPECT_EQ(runtime.refcount(), base);
}
