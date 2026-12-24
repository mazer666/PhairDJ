// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * waveform.hpp — Peak extraction from an audio file.
 *
 * The peaks of a track are collected by decoding the file once and keeping
 * the loudest frame of every bin.  The extraction needs neither a deck nor
 * an engine instance: it works on a path.
 *
 * The helper is shared by the deck-bound computation (the file that is on a
 * deck) and the path-bound computation (the file the caller names), so that
 * both produce the same peaks for the same material.
 */

#pragma once

#include "decoder.hpp"

#include <cmath>
#include <cstdint>
#include <string>
#include <vector>

namespace phairdj {

/** Result of a peak extraction from a file. */
enum class WaveformStatus {
    Ok,         ///< The peaks were collected.
    OpenFailed, ///< The file could not be opened or is not an audio file.
    EmptyFile,  ///< The file holds no audio frames.
};

/** Number of frames the decoder delivers per call. */
constexpr uint32_t WAVEFORM_CHUNK_FRAMES = 4096;

/**
 * Collect the peak of every bin of a file.
 *
 * `out_min` and `out_max` hold `num_bins` floats each.  The display is
 * symmetric, so `out_min[i]` is the negative of `out_max[i]`.
 *
 * `target_sample_rate` is the rate the file is decoded at; 0 keeps the
 * native rate of the file.  The rate of the decoded stream is reported in
 * `out_sample_rate`, which may be null.
 *
 * The call decodes the whole file and blocks — it belongs on a worker
 * thread, never in the audio callback.
 */
inline WaveformStatus compute_file_peaks(const std::string& path,
                                         uint32_t           num_bins,
                                         uint32_t           target_sample_rate,
                                         float*             out_min,
                                         float*             out_max,
                                         uint32_t*          out_sample_rate) {
    auto decoder = Decoder::open(path, target_sample_rate);
    if (!decoder) return WaveformStatus::OpenFailed;

    const AudioInfo& info = decoder->info();
    if (info.total_frames == 0) return WaveformStatus::EmptyFile;
    if (out_sample_rate) *out_sample_rate = info.sample_rate;

    // Pre-fill the output with silence, so that bins the file does not
    // reach hold a valid value.
    for (uint32_t i = 0; i < num_bins; ++i) {
        out_min[i] = 0.0f;
        out_max[i] = 0.0f;
    }

    const double frames_per_bin =
        static_cast<double>(info.total_frames) / static_cast<double>(num_bins);

    std::vector<float> buffer(WAVEFORM_CHUNK_FRAMES * 2);
    uint64_t frames_done = 0;

    while (true) {
        uint32_t got = 0;
        const DecodeResult result =
            decoder->read_frames(buffer.data(), WAVEFORM_CHUNK_FRAMES, got);
        if (got == 0) break;

        for (uint32_t frame = 0; frame < got; ++frame) {
            const uint64_t index = frames_done + frame;
            const uint32_t bin = static_cast<uint32_t>(
                static_cast<double>(index) / frames_per_bin);
            if (bin >= num_bins) break;

            // Mono RMS-ish peak: the average of the absolute values of L and R.
            const float left = std::abs(buffer[frame * 2]);
            const float right = std::abs(buffer[frame * 2 + 1]);
            const float peak = (left + right) * 0.5f;

            if (peak > out_max[bin]) out_max[bin] = peak;
            out_min[bin] = -out_max[bin];  // symmetric display
        }

        frames_done += got;
        if (result == DecodeResult::EndOfFile) break;
        if (result != DecodeResult::Ok) break;
    }

    return WaveformStatus::Ok;
}

} // namespace phairdj
