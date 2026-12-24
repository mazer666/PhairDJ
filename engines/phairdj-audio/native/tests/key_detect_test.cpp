// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * key_detect_test.cpp — Tests of the musical key detection.
 *
 * A triad of sine tones is written to a real WAV file, analysed through the
 * C ABI and checked against the expected key.  The path under test is the
 * decoder → the chroma estimator → the Krumhansl profile correlation; no
 * mock and no stub is involved.
 *
 * The tests also cover the two failure modes of the C ABI (a null argument
 * and an unreadable file) and prove that two runs on the same file yield the
 * same key (AC-M4-07).
 */

#include "key_detect.hpp"
#include "phairdj_engine.h"

#include <gtest/gtest.h>
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <stdexcept>
#include <string>
#include <vector>

namespace {

constexpr uint32_t SAMPLE_RATE = 44100;

/// Ratio of the circumference to the diameter of a circle.
constexpr double PI = 3.14159265358979323846;

/// Frequency of a MIDI note.
double midi_to_frequency(int midi) {
    return 440.0 * std::pow(2.0, (static_cast<double>(midi) - 69.0) / 12.0);
}

/// Write a little-endian 16-bit PCM stereo WAV file.
void write_wav(const std::filesystem::path& path,
               const std::vector<float>& mono,
               uint32_t sample_rate) {
    std::ofstream out(path, std::ios::binary);
    if (!out) throw std::runtime_error("cannot open WAV file for writing");

    const auto frames = static_cast<uint32_t>(mono.size());
    const uint32_t data_bytes = frames * 4;   // 2 channels * 2 bytes

    const auto u32 = [](uint32_t v) {
        return std::vector<char>{ static_cast<char>(v & 0xFF),
                                  static_cast<char>((v >> 8) & 0xFF),
                                  static_cast<char>((v >> 16) & 0xFF),
                                  static_cast<char>((v >> 24) & 0xFF) };
    };
    const auto u16 = [](uint16_t v) {
        return std::vector<char>{ static_cast<char>(v & 0xFF),
                                  static_cast<char>((v >> 8) & 0xFF) };
    };
    const auto write = [&out](const std::vector<char>& bytes) {
        out.write(bytes.data(), static_cast<std::streamsize>(bytes.size()));
    };

    write({ 'R', 'I', 'F', 'F' });
    write(u32(36 + data_bytes));
    write({ 'W', 'A', 'V', 'E' });
    write({ 'f', 'm', 't', ' ' });
    write(u32(16));               // size of the format chunk
    write(u16(1));                // PCM
    write(u16(2));                // channels
    write(u32(sample_rate));
    write(u32(sample_rate * 4));  // byte rate
    write(u16(4));                // block align
    write(u16(16));               // bits per sample
    write({ 'd', 'a', 't', 'a' });
    write(u32(data_bytes));

    for (float sample : mono) {
        const float clamped = std::clamp(sample, -1.0f, 1.0f);
        const auto value = static_cast<int16_t>(
            std::lround(static_cast<double>(clamped) * 32767.0));
        write(u16(static_cast<uint16_t>(value)));
        write(u16(static_cast<uint16_t>(value)));
    }
}

/// A triad of sine tones written to a temporary WAV file.
class TempChord {
public:
    TempChord(const std::string& name, const std::vector<int>& midi_notes) {
        path_ = std::filesystem::temp_directory_path() / name;

        const auto frames = static_cast<uint64_t>(SECONDS * SAMPLE_RATE);
        std::vector<float> mono(frames, 0.0f);

        // Equal amplitudes: the three tones must weigh the same in the chroma
        // profile, otherwise the estimate depends on the mixing.
        constexpr float AMPLITUDE = 0.25f;
        for (const int midi : midi_notes) {
            const double frequency = midi_to_frequency(midi);
            for (uint64_t i = 0; i < frames; ++i) {
                const double phase = 2.0 * PI * frequency *
                                     static_cast<double>(i) /
                                     static_cast<double>(SAMPLE_RATE);
                mono[i] += static_cast<float>(AMPLITUDE * std::sin(phase));
            }
        }

        write_wav(path_, mono, SAMPLE_RATE);
    }

    ~TempChord() {
        std::error_code ec;
        std::filesystem::remove(path_, ec);
    }

    TempChord(const TempChord&) = delete;
    TempChord& operator=(const TempChord&) = delete;

    const std::filesystem::path& path() const { return path_; }

private:
    static constexpr double SECONDS = 12.0;
    std::filesystem::path path_;
};

/// The key the C ABI reports for a file.
std::string analyse_key(const std::filesystem::path& path) {
    char key[16] = {};
    const PhairdjResult status =
        phairdj_engine_analyse_file_key(path.c_str(), key, sizeof(key));
    EXPECT_EQ(status, PhairdjResult_Ok);
    return std::string(key);
}

} // namespace

// ---------------------------------------------------------------------------
// The estimator
// ---------------------------------------------------------------------------

TEST(KeyDetect, NamesTheKeysInTheCamelotSpelling) {
    EXPECT_EQ(phairdj::key_name(0, false), "C");
    EXPECT_EQ(phairdj::key_name(1, false), "Db");
    EXPECT_EQ(phairdj::key_name(2, false), "D");
    EXPECT_EQ(phairdj::key_name(3, false), "Eb");
    EXPECT_EQ(phairdj::key_name(4, false), "E");
    EXPECT_EQ(phairdj::key_name(5, false), "F");
    EXPECT_EQ(phairdj::key_name(6, false), "F#");
    EXPECT_EQ(phairdj::key_name(7, false), "G");
    EXPECT_EQ(phairdj::key_name(8, false), "Ab");
    EXPECT_EQ(phairdj::key_name(9, false), "A");
    EXPECT_EQ(phairdj::key_name(10, false), "Bb");
    EXPECT_EQ(phairdj::key_name(11, false), "B");

    EXPECT_EQ(phairdj::key_name(0, true), "Cm");
    EXPECT_EQ(phairdj::key_name(1, true), "C#m");
    EXPECT_EQ(phairdj::key_name(2, true), "Dm");
    EXPECT_EQ(phairdj::key_name(3, true), "Ebm");
    EXPECT_EQ(phairdj::key_name(4, true), "Em");
    EXPECT_EQ(phairdj::key_name(5, true), "Fm");
    EXPECT_EQ(phairdj::key_name(6, true), "F#m");
    EXPECT_EQ(phairdj::key_name(7, true), "Gm");
    EXPECT_EQ(phairdj::key_name(8, true), "G#m");
    EXPECT_EQ(phairdj::key_name(9, true), "Am");
    EXPECT_EQ(phairdj::key_name(10, true), "Bbm");
    EXPECT_EQ(phairdj::key_name(11, true), "Bm");
}

TEST(KeyDetect, DetectsTheKeyOfAMajorChord) {
    // C4, E4, G4
    TempChord chord("phairdj_key_c_major.wav", {60, 64, 67});
    EXPECT_EQ(analyse_key(chord.path()), "C");
}

TEST(KeyDetect, DetectsTheKeyOfAMinorChord) {
    // A3, C4, E4
    TempChord chord("phairdj_key_a_minor.wav", {57, 60, 64});
    EXPECT_EQ(analyse_key(chord.path()), "Am");
}

TEST(KeyDetect, DetectsTheKeyOfAnFSharpMinorChord) {
    // F#3, A3, C#4
    TempChord chord("phairdj_key_fsharp_minor.wav", {54, 57, 61});
    EXPECT_EQ(analyse_key(chord.path()), "F#m");
}

TEST(KeyDetect, IsDeterministicAcrossTwoRuns) {
    TempChord chord("phairdj_key_deterministic.wav", {57, 60, 64});

    const std::string first = analyse_key(chord.path());
    const std::string second = analyse_key(chord.path());

    EXPECT_EQ(first, second);
}

TEST(KeyDetect, RefusesNullArguments) {
    char key[16] = {};

    EXPECT_EQ(phairdj_engine_analyse_file_key(nullptr, key, sizeof(key)),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_analyse_file_key("track.wav", nullptr, sizeof(key)),
              PhairdjResult_InvalidArg);
}

TEST(KeyDetect, RefusesATooSmallBuffer) {
    char key[2] = {};
    TempChord chord("phairdj_key_small_buffer.wav", {60, 64, 67});

    EXPECT_EQ(phairdj_engine_analyse_file_key(chord.path().c_str(), key, 0),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_analyse_file_key(chord.path().c_str(), key, 1),
              PhairdjResult_InvalidArg);
    EXPECT_EQ(phairdj_engine_analyse_file_key(chord.path().c_str(), key, 2),
              PhairdjResult_InvalidArg);
}

TEST(KeyDetect, ReportsAnIoErrorForAMissingFile) {
    const std::filesystem::path missing =
        std::filesystem::temp_directory_path() / "phairdj_key_missing.wav";
    std::error_code ec;
    std::filesystem::remove(missing, ec);

    char key[16] = {};

    EXPECT_EQ(phairdj_engine_analyse_file_key(missing.c_str(), key, sizeof(key)),
              PhairdjResult_Io);
}
