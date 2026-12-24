// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * key_detect.hpp — Musical key detection with a chroma profile.
 *
 * The estimator works on a mono downmix of the first minute of a track:
 *
 *   1. A windowed FFT yields the magnitude spectrum of every analysis frame.
 *   2. The spectral peaks are located.  Every peak is assigned to the pitch
 *      class of its *fundamental* (harmonic matching), so that the harmonics
 *      of a note do not spread its energy over foreign pitch classes.
 *   3. The twelve pitch classes form the chroma profile of the track.
 *   4. The chroma profile is correlated with the 24 Krumhansl-Kessler key
 *      profiles — twelve major and twelve minor, each rotated by its tonic.
 *      The best correlation names the key.
 *
 * The result is deterministic: the same file always yields the same key.
 * The estimator runs offline (not in the audio callback); call it from a
 * background analysis thread.
 */

#pragma once

#include <cstdint>
#include <string>

namespace phairdj {

/** Energy of the twelve pitch classes, normalised to a sum of one. */
struct ChromaProfile {
    double energy[12] = {};
};

/** Result of one key estimation. */
struct KeyEstimate {
    std::string key;        ///< Key name, for example "C" or "Am".
    ChromaProfile chroma;   ///< Normalised pitch-class energy.
    double correlation;     ///< Correlation of the winning key profile.
    bool reliable;          ///< False when the audio carries no clear pitch.
};

/**
 * Estimate the musical key of `samples`.
 *
 * @param samples      Pointer to interleaved stereo float PCM.
 * @param frame_count  Number of stereo frames.
 * @param sample_rate  Sample rate of `samples` (e.g. 44100).
 */
KeyEstimate estimate_key(const float* samples,
                          uint64_t     frame_count,
                          uint32_t     sample_rate);

/**
 * Name of a key in the spelling the Camelot notation uses.
 *
 * @param pitch_class  Pitch class in the range 0 … 11 (0 = C, 4 = E).
 * @param minor       True for a minor key.
 */
std::string key_name(int pitch_class, bool minor);

} // namespace phairdj
