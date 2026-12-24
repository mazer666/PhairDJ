// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * loudness.hpp — K-weighted loudness and peak measurement (ITU-R BS.1770-4).
 *
 * The meter measures a file in one pass:
 *
 *   1. Every channel is filtered with the K-weighting curve of
 *      ITU-R BS.1770-4 (a high-shelf filter followed by the RLB
 *      high-pass).  The coefficients are derived from the analog
 *      prototypes of the recommendation with a bilinear transform, so
 *      the meter is exact at 48 kHz and correct at every other rate.
 *   2. The mean square of the weighted signal is collected in 100 ms
 *      blocks; every 400 ms window of four blocks becomes one gating
 *      block.  The loudness of a block is -0.691 + 10 log10(z).
 *   3. The integrated loudness is the loudness of the mean of the
 *      blocks that pass the absolute gate (-70 LUFS) and the relative
 *      gate (10 LU below the mean loudness of the absolutely gated
 *      blocks).
 *   4. The sample peak is the largest absolute sample of the file; the
 *      true peak is the largest value of the band-limited reconstruction
 *      of the signal (four times oversampled).  The auto gain needs the
 *      true peak, because the intersample peaks are the ones that clip.
 *
 * The meter is a stream processor: it never holds the whole file in
 * memory.  It runs offline (not in the audio callback); call it from a
 * background analysis thread.
 */

#pragma once

#include <cstdint>
#include <vector>

namespace phairdj {

/** Loudness reported for a signal that carries no measurable energy. */
constexpr float SILENCE_LUFS = -70.0f;

/** Peak level reported for a signal without a sample above zero. */
constexpr float SILENCE_PEAK_DBFS = -120.0f;

/** Result of a loudness measurement. */
struct LoudnessMeasurement {
    /** False when the file holds no measurable signal (silence). */
    bool  has_signal;
    /** K-weighted integrated loudness in LUFS. */
    float integrated_lufs;
    /** Sample peak in dBFS. */
    float peak_dbfs;
    /** True peak (four times oversampled) in dBFS. */
    float true_peak_dbfs;
};

/**
 * Streaming meter for the integrated loudness and the peaks of a file.
 *
 * The meter expects interleaved stereo float PCM at the sample rate it
 * was constructed with.  Feed the file in as many chunks as convenient;
 * `finish()` returns the measurement of everything that was fed.
 */
class LoudnessMeter {
public:
    /** Create a meter for `sample_rate` (e.g. 44100). */
    explicit LoudnessMeter(uint32_t sample_rate);

    /**
     * Feed `frames` interleaved stereo frames to the meter.
     *
     * The samples are expected in the range -1.0 … 1.0; values above
     * that are accepted and reported as they are.
     */
    void process(const float* interleaved, uint32_t frames);

    /** The measurement of everything that was fed to the meter. */
    LoudnessMeasurement finish() const;

private:
    /** A second order section in direct form I. */
    struct Biquad {
        double b0 = 1.0, b1 = 0.0, b2 = 0.0, a1 = 0.0, a2 = 0.0;
        double x1 = 0.0, x2 = 0.0, y1 = 0.0, y2 = 0.0;

        /** Filter one sample. */
        double run(double x);
    };

    /** Close a 100 ms block and open the next one. */
    void push_block(double energy);

    /** Feed one frame to the true-peak reconstruction. */
    void push_frame(double left, double right);

    Biquad shelf_left_;
    Biquad shelf_right_;
    Biquad highpass_left_;
    Biquad highpass_right_;

    /** Frames of one 100 ms block. */
    uint32_t block_frames_;
    /** Frames collected in the current block. */
    uint32_t block_count_ = 0;
    /** Sum of the squares of the current block, per channel. */
    double sum_left_ = 0.0;
    double sum_right_ = 0.0;

    /** The last four block energies (the window of one gating block). */
    double recent_[4] = {0.0, 0.0, 0.0, 0.0};
    /** Write position in `recent_`. */
    int recent_pos_ = 0;
    /** Number of blocks pushed so far. */
    uint64_t block_count_total_ = 0;
    /** Mean square of every gating block. */
    std::vector<double> window_energies_;

    /** Largest absolute sample seen so far. */
    double sample_peak_ = 0.0;
    /** Largest absolute value of the oversampled reconstruction. */
    double true_peak_ = 0.0;

    /** Taps of the interpolation filter, one row per oversampling phase. */
    std::vector<float> taps_;
    /** Ring buffer with the samples the reconstruction needs. */
    std::vector<double> history_left_;
    std::vector<double> history_right_;
    /** Write position in the ring buffer. */
    std::size_t history_pos_ = 0;
    /** Frames fed to the meter so far. */
    uint64_t frames_seen_ = 0;
};

} // namespace phairdj
