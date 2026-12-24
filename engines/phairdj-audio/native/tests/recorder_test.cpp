// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * recorder_test.cpp — Tests for the master mix recorder.
 *
 * The behaviour under test: the master output behind the peak limiter is
 * recorded into a WAV file without the audio callback ever blocking,
 * allocating or writing to the disk.
 *
 * The identifier `RECORD-001` is proposed for the requirement baseline; it
 * is not part of `REQUIREMENTS.md` yet, and the product steward owns the
 * identifier set.
 *
 * The recorder itself is tested directly, so the expectations do not depend
 * on an audio device.  The C ABI is tested through a real engine, which
 * also proves that the master output really reaches the file.
 *
 * Every recorded file is read back with libsndfile: a recording that only
 * claims to be a WAV file is not a recording.
 */

#include "phairdj_engine.h"

#include "recorder.hpp"

#include <gtest/gtest.h>
#include <sndfile.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <string>
#include <vector>

namespace {

constexpr uint32_t kSampleRate = 44100;

/** Frames the test signal holds (0.25 s). */
constexpr uint32_t kSignalFrames = kSampleRate / 4;

/** Level of the test signal. */
constexpr float kLevel = 0.25f;

std::filesystem::path test_directory() {
    static const std::filesystem::path dir = [] {
        std::filesystem::path p =
            std::filesystem::temp_directory_path() / "phairdj_native_tests";
        std::filesystem::create_directories(p);
        return p;
    }();
    return dir;
}

void write_u16(std::ofstream& out, uint16_t value) {
    out.write(reinterpret_cast<const char*>(&value), sizeof(value));
}

void write_u32(std::ofstream& out, uint32_t value) {
    out.write(reinterpret_cast<const char*>(&value), sizeof(value));
}

/**
 * Write a 16 bit stereo WAV file with a constant level.
 *
 * A constant signal keeps the expectations independent of the playback
 * position, which matters when a real output device consumes the pad at the
 * same time as the test renders it.
 */
std::string write_dc_wav(const std::string& name, uint32_t frames, float level) {
    const std::filesystem::path path = test_directory() / name;
    std::ofstream out(path, std::ios::binary);
    if (!out) return {};

    const int16_t sample = static_cast<int16_t>(level * 32767.0f);
    const uint32_t data_bytes = frames * 2 * static_cast<uint32_t>(sizeof(int16_t));

    out.write("RIFF", 4);
    write_u32(out, 36u + data_bytes);
    out.write("WAVE", 4);
    out.write("fmt ", 4);
    write_u32(out, 16u);
    write_u16(out, 1u);
    write_u16(out, 2u);
    write_u32(out, kSampleRate);
    write_u32(out, kSampleRate * 4u);
    write_u16(out, 4u);
    write_u16(out, 16u);
    out.write("data", 4);
    write_u32(out, data_bytes);
    for (uint32_t i = 0; i < frames; ++i) {
        write_u16(out, static_cast<uint16_t>(sample));
        write_u16(out, static_cast<uint16_t>(sample));
    }
    out.close();

    return path.string();
}

/** The result of reading a recorded file back. */
struct RecordingInfo {
    bool    readable = false;
    int     channels = 0;
    int     sample_rate = 0;
    int64_t frames = 0;
    float   peak = 0.0f;
};

/** Read a recorded file with libsndfile and measure its peak. */
RecordingInfo read_recording(const std::string& path) {
    RecordingInfo info;

    SF_INFO sf_info{};
    SNDFILE* file = sf_open(path.c_str(), SFM_READ, &sf_info);
    if (file == nullptr) return info;

    info.readable = true;
    info.channels = sf_info.channels;
    info.sample_rate = sf_info.samplerate;
    info.frames = sf_info.frames;

    std::vector<float> samples(2048);
    while (true) {
        // libsndfile counts frames; every frame holds one sample per channel.
        const sf_count_t wanted =
            static_cast<sf_count_t>(samples.size() / static_cast<size_t>(sf_info.channels));
        const sf_count_t got = sf_readf_float(file, samples.data(), wanted);
        if (got <= 0) break;
        for (sf_count_t i = 0; i < got * sf_info.channels; ++i) {
            info.peak = std::max(info.peak, std::fabs(samples[static_cast<size_t>(i)]));
        }
    }

    sf_close(file);
    return info;
}

/** A sine signal, written as interleaved stereo floats. */
std::vector<float> sine_signal(uint32_t frames) {
    std::vector<float> signal(static_cast<size_t>(frames) * 2);
    for (uint32_t i = 0; i < frames; ++i) {
        const float phase = 2.0f * 3.14159265f * 440.0f *
                            static_cast<float>(i) / static_cast<float>(kSampleRate);
        const float value = kLevel * std::sin(phase);
        signal[static_cast<size_t>(i) * 2] = value;
        signal[static_cast<size_t>(i) * 2 + 1] = value;
    }
    return signal;
}

/** A path of a recording file that no test has written yet. */
std::string recording_path(const std::string& name) {
    return (test_directory() / name).string();
}

} // namespace

// ---------------------------------------------------------------------------
// The recorder
// ---------------------------------------------------------------------------

TEST(Recorder, WritesAValidWavFile) {
    const std::string path = recording_path("recorder_direct.wav");
    std::filesystem::remove(path);

    phairdj::Recorder recorder(kSampleRate);
    ASSERT_EQ(recorder.start(path), phairdj::RecorderError::None);
    EXPECT_TRUE(recorder.is_recording());

    const std::vector<float> signal = sine_signal(kSignalFrames);
    recorder.push(signal.data(), kSignalFrames);

    uint64_t frames_written = 0;
    uint64_t dropped = 0;
    ASSERT_EQ(recorder.stop(&frames_written, &dropped), phairdj::RecorderError::None);
    EXPECT_FALSE(recorder.is_recording());
    EXPECT_EQ(dropped, 0u);
    EXPECT_EQ(frames_written, kSignalFrames);
    EXPECT_EQ(recorder.recorded_frames(), kSignalFrames);

    const RecordingInfo info = read_recording(path);
    ASSERT_TRUE(info.readable);
    EXPECT_EQ(info.channels, 2);
    EXPECT_EQ(info.sample_rate, static_cast<int>(kSampleRate));
    EXPECT_EQ(info.frames, static_cast<int64_t>(kSignalFrames));
    EXPECT_GT(info.peak, 0.1f);
}

TEST(Recorder, RefusesASecondRecording) {
    const std::string path = recording_path("recorder_twice.wav");
    std::filesystem::remove(path);

    phairdj::Recorder recorder(kSampleRate);
    ASSERT_EQ(recorder.start(path), phairdj::RecorderError::None);
    EXPECT_EQ(recorder.start(path), phairdj::RecorderError::AlreadyRecording);

    // The second start must not disturb the running recording.
    EXPECT_TRUE(recorder.is_recording());
    const std::vector<float> signal = sine_signal(1024);
    recorder.push(signal.data(), 1024);

    uint64_t frames_written = 0;
    ASSERT_EQ(recorder.stop(&frames_written, nullptr), phairdj::RecorderError::None);
    EXPECT_EQ(frames_written, 1024u);
}

TEST(Recorder, StoppingAnIdleRecorderIsSafe) {
    phairdj::Recorder recorder(kSampleRate);

    uint64_t frames_written = 123;
    uint64_t dropped = 456;
    ASSERT_EQ(recorder.stop(&frames_written, &dropped), phairdj::RecorderError::None);
    EXPECT_EQ(frames_written, 0u);
    EXPECT_EQ(dropped, 0u);
    EXPECT_FALSE(recorder.is_recording());
    EXPECT_EQ(recorder.recorded_frames(), 0u);
}

TEST(Recorder, ReportsAMissingFile) {
    phairdj::Recorder recorder(kSampleRate);
    const std::string path = recording_path("no_such_directory/recorder_missing.wav");

    EXPECT_EQ(recorder.start(path), phairdj::RecorderError::IoError);
    EXPECT_FALSE(recorder.is_recording());
}

// ---------------------------------------------------------------------------
// The C ABI
// ---------------------------------------------------------------------------

TEST(RecorderEngine, RecordsTheMasterMix) {
    const std::string wav_path = recording_path("recorder_engine_input.wav");
    write_dc_wav("recorder_engine_input.wav", kSampleRate, kLevel);

    const std::string out_path = recording_path("recorder_engine.wav");
    std::filesystem::remove(out_path);

    PhairdjEngineConfig config{};
    config.sample_rate = kSampleRate;
    config.buffer_size = 128;
    config.channel_count = 2;

    PhairdjEngine* engine = phairdj_engine_create(&config);
    ASSERT_NE(engine, nullptr);

    ASSERT_EQ(phairdj_engine_start_recording(engine, out_path.c_str()), 0);
    EXPECT_TRUE(phairdj_engine_is_recording(engine));

    // The sampler is the shortest path to a signal on the master bus: it
    // decodes on the calling thread, so the render is deterministic.
    ASSERT_EQ(phairdj_engine_load_sample(engine, 0, wav_path.c_str()), 0);
    ASSERT_EQ(phairdj_engine_trigger_sample(engine, 0), 0);

    std::vector<float> block(256 * 2);
    for (int i = 0; i < 8; ++i) {
        ASSERT_EQ(phairdj_engine_render_block(engine, block.data(), 256), 0);
    }
    EXPECT_GT(phairdj_engine_recorded_frames(engine), 0u);

    uint64_t frames_written = 0;
    uint64_t dropped = 0;
    ASSERT_EQ(phairdj_engine_stop_recording(engine, &frames_written, &dropped), 0);
    EXPECT_FALSE(phairdj_engine_is_recording(engine));
    EXPECT_GT(frames_written, 0u);
    EXPECT_EQ(dropped, 0u);

    const RecordingInfo info = read_recording(out_path);
    ASSERT_TRUE(info.readable);
    EXPECT_EQ(info.channels, 2);
    EXPECT_EQ(info.sample_rate, static_cast<int>(kSampleRate));
    EXPECT_GT(info.frames, 0);
    EXPECT_GT(info.peak, 0.01f);

    phairdj_engine_destroy(engine);
}

TEST(RecorderEngine, RefusesASecondRecording) {
    const std::string out_path = recording_path("recorder_engine_twice.wav");
    std::filesystem::remove(out_path);

    PhairdjEngineConfig config{};
    config.sample_rate = kSampleRate;
    config.buffer_size = 128;
    config.channel_count = 2;

    PhairdjEngine* engine = phairdj_engine_create(&config);
    ASSERT_NE(engine, nullptr);

    ASSERT_EQ(phairdj_engine_start_recording(engine, out_path.c_str()), 0);
    // The second start is refused, the first recording keeps running.
    EXPECT_NE(phairdj_engine_start_recording(engine, out_path.c_str()), 0);
    EXPECT_TRUE(phairdj_engine_is_recording(engine));

    uint64_t frames_written = 0;
    EXPECT_EQ(phairdj_engine_stop_recording(engine, &frames_written, nullptr), 0);

    phairdj_engine_destroy(engine);
}

TEST(RecorderEngine, StoppingAnIdleRecorderIsSafe) {
    PhairdjEngineConfig config{};
    config.sample_rate = kSampleRate;
    config.buffer_size = 128;
    config.channel_count = 2;

    PhairdjEngine* engine = phairdj_engine_create(&config);
    ASSERT_NE(engine, nullptr);

    uint64_t frames_written = 7;
    uint64_t dropped = 7;
    EXPECT_EQ(phairdj_engine_stop_recording(engine, &frames_written, &dropped), 0);
    EXPECT_EQ(frames_written, 0u);
    EXPECT_EQ(dropped, 0u);
    EXPECT_FALSE(phairdj_engine_is_recording(engine));
    EXPECT_EQ(phairdj_engine_recorded_frames(engine), 0u);

    phairdj_engine_destroy(engine);
}

TEST(RecorderEngine, RefusesAnEmptyPath) {
    PhairdjEngineConfig config{};
    config.sample_rate = kSampleRate;
    config.buffer_size = 128;
    config.channel_count = 2;

    PhairdjEngine* engine = phairdj_engine_create(&config);
    ASSERT_NE(engine, nullptr);

    EXPECT_NE(phairdj_engine_start_recording(engine, ""), 0);
    EXPECT_NE(phairdj_engine_start_recording(engine, nullptr), 0);
    EXPECT_FALSE(phairdj_engine_is_recording(engine));

    phairdj_engine_destroy(engine);
}
