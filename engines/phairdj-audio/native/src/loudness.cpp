// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * loudness.cpp — K-weighted loudness and peak measurement (ITU-R BS.1770-4).
 *
 * The implementation follows the recommendation:
 *
 *   1. The K-weighting consists of a high-shelf filter (1681.97 Hz,
 *      Q = 0.707, +4 dB) and the RLB high-pass (38.14 Hz,
 *      Q = 0.500).  Both are derived from the analog prototypes of the
 *      recommendation with a bilinear transform; at 48 kHz they yield
 *      the coefficients printed in the standard.
 *   2. The meter collects the mean square of the weighted signal in
 *      blocks of 100 ms and forms the gating blocks of 400 ms from four
 *      consecutive blocks (75 % overlap).
 *   3. The loudness of a block is -0.691 + 10 log10(z).  The absolute
 *      gate is -70 LUFS; the relative gate is 10 LU below the mean
 *      loudness of the absolutely gated blocks.
 *   4. The integrated loudness is the loudness of the mean of the
 *      blocks that pass both gates.
 *   5. The true peak is the largest value of the band-limited
 *      reconstruction of the signal.  The reconstruction uses four
 *      times oversampling with a windowed sinc kernel.
 */

#include "loudness.hpp"

#include <algorithm>
#include <cmath>

namespace phairdj {
namespace {

// ---------------------------------------------------------------------------
// Constants of the K-weighting  (ITU-R BS.1770-4)
// ---------------------------------------------------------------------------

/** Corner frequency of the high-shelf filter, in Hz. */
constexpr double SHELF_FREQUENCY = 1681.974450955533;

/** Quality factor of the high-shelf filter. */
constexpr double SHELF_Q = 0.7071752369554196;

/** Gain of the high-shelf filter, in dB. */
constexpr double SHELF_GAIN_DB = 3.999843853973347;

/** Exponent that turns the shelf gain into the gain of the lower band. */
constexpr double SHELF_LOW_BAND_EXPONENT = 0.4996667741545416;

/** Corner frequency of the RLB high-pass filter, in Hz. */
constexpr double HIGHPASS_FREQUENCY = 38.13547087602444;

/** Quality factor of the RLB high-pass filter. */
constexpr double HIGHPASS_Q = 0.5003270373238773;

// ---------------------------------------------------------------------------
// Constants of the measurement
// ---------------------------------------------------------------------------

/** Offset of the loudness formula of the recommendation, in LUFS. */
constexpr double LOUDNESS_OFFSET = -0.691;

/** Absolute gating threshold of the recommendation, in LUFS. */
constexpr double ABSOLUTE_GATE_LUFS = -70.0;

/** Distance of the relative gate below the mean loudness, in LU. */
constexpr double RELATIVE_GATE_DISTANCE = 10.0;

/** Length of a gating block, in seconds. */
constexpr double GATING_BLOCK_SECONDS = 0.4;

/** Hop between two gating blocks, in seconds. */
constexpr double GATING_HOP_SECONDS = 0.1;

/** Number of gating blocks one measurement block covers. */
constexpr std::size_t BLOCKS_PER_WINDOW =
    static_cast<std::size_t>(GATING_BLOCK_SECONDS / GATING_HOP_SECONDS);

/** Oversampling factor of the true-peak reconstruction. */
constexpr int OVERSAMPLE_FACTOR = 4;

/** Taps per phase of the interpolation filter (an odd number). */
constexpr int TAPS_PER_PHASE = 23;

/** Half of the tap count of the interpolation filter. */
constexpr int TAP_HALF = (TAPS_PER_PHASE - 1) / 2;

/** Ratio of the circumference to the diameter of a circle. */
constexpr double PI = 3.14159265358979323846;

/** The sinc function of the interpolation kernel. */
double sinc(double x) {
    if (std::abs(x) < 1e-12) return 1.0;
    return std::sin(PI * x) / (PI * x);
}

/** The Blackman window over the symmetric tap range. */
double blackman(int offset) {
    return 0.42 + 0.5 * std::cos(PI * offset / TAP_HALF) +
           0.08 * std::cos(2.0 * PI * offset / TAP_HALF);
}

/** The amplitude of a peak in dBFS; silence reports the floor. */
float peak_to_dbfs(double amplitude) {
    if (!(amplitude > 0.0)) return SILENCE_PEAK_DBFS;
    return static_cast<float>(20.0 * std::log10(amplitude));
}

} // namespace

// ---------------------------------------------------------------------------
// Biquad
// ---------------------------------------------------------------------------

double LoudnessMeter::Biquad::run(double x) {
    const double y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
    x2 = x1;
    x1 = x;
    y2 = y1;
    y1 = y;
    return y;
}

namespace {

/** The coefficients of a second order section. */
struct FilterCoefficients {
    double b0 = 1.0, b1 = 0.0, b2 = 0.0, a1 = 0.0, a2 = 0.0;
};

/** The high-shelf filter of the K-weighting (analog prototype + bilinear). */
FilterCoefficients make_shelf(double sample_rate) {
    const double k = std::tan(PI * SHELF_FREQUENCY / sample_rate);
    const double vh = std::pow(10.0, SHELF_GAIN_DB / 20.0);
    const double vb = std::pow(vh, SHELF_LOW_BAND_EXPONENT);
    const double a0 = 1.0 + k / SHELF_Q + k * k;

    FilterCoefficients filter;
    filter.b0 = (vh + vb * k / SHELF_Q + k * k) / a0;
    filter.b1 = 2.0 * (k * k - vh) / a0;
    filter.b2 = (vh - vb * k / SHELF_Q + k * k) / a0;
    filter.a1 = 2.0 * (k * k - 1.0) / a0;
    filter.a2 = (1.0 - k / SHELF_Q + k * k) / a0;
    return filter;
}

/** The RLB high-pass filter of the K-weighting. */
FilterCoefficients make_highpass(double sample_rate) {
    const double k = std::tan(PI * HIGHPASS_FREQUENCY / sample_rate);
    const double a0 = 1.0 + k / HIGHPASS_Q + k * k;

    FilterCoefficients filter;
    filter.b0 = 1.0;
    filter.b1 = -2.0;
    filter.b2 = 1.0;
    filter.a1 = 2.0 * (k * k - 1.0) / a0;
    filter.a2 = (1.0 - k / HIGHPASS_Q + k * k) / a0;
    return filter;
}

} // namespace

// ---------------------------------------------------------------------------
// Meter
// ---------------------------------------------------------------------------

LoudnessMeter::LoudnessMeter(uint32_t sample_rate)
    : block_frames_(static_cast<uint32_t>(
          std::lround(static_cast<double>(sample_rate) * GATING_HOP_SECONDS)))
{
    const double rate = static_cast<double>(sample_rate);
    const FilterCoefficients shelf = make_shelf(rate);
    const FilterCoefficients highpass = make_highpass(rate);

    shelf_left_.b0 = shelf.b0;
    shelf_left_.b1 = shelf.b1;
    shelf_left_.b2 = shelf.b2;
    shelf_left_.a1 = shelf.a1;
    shelf_left_.a2 = shelf.a2;
    shelf_right_ = shelf_left_;
    highpass_left_.b0 = highpass.b0;
    highpass_left_.b1 = highpass.b1;
    highpass_left_.b2 = highpass.b2;
    highpass_left_.a1 = highpass.a1;
    highpass_left_.a2 = highpass.a2;
    highpass_right_ = highpass_left_;

    if (block_frames_ == 0) block_frames_ = 1;

    // The interpolation filter of the true peak: one row per oversampling
    // phase, every row a windowed sinc kernel.  The kernel is normalised
    // so that the phase zero sums to one — the other phases must not
    // contribute to a constant signal.
    taps_.resize(static_cast<std::size_t>(OVERSAMPLE_FACTOR) * TAPS_PER_PHASE);
    double sum_zero = 0.0;
    for (int offset = -TAP_HALF; offset <= TAP_HALF; ++offset) {
        sum_zero += blackman(offset) * sinc(static_cast<double>(offset));
    }
    const double gain = (sum_zero > 0.0) ? 1.0 / sum_zero : 1.0;
    for (int phase = 0; phase < OVERSAMPLE_FACTOR; ++phase) {
        for (int tap = 0; tap < TAPS_PER_PHASE; ++tap) {
            const int offset = tap - TAP_HALF;
            const double shift = static_cast<double>(phase) /
                                 static_cast<double>(OVERSAMPLE_FACTOR);
            taps_[static_cast<std::size_t>(phase) * TAPS_PER_PHASE +
                  static_cast<std::size_t>(tap)] =
                static_cast<float>(gain * blackman(offset) *
                                   sinc(static_cast<double>(offset) + shift));
        }
    }

    history_left_.assign(static_cast<std::size_t>(TAPS_PER_PHASE), 0.0);
    history_right_.assign(static_cast<std::size_t>(TAPS_PER_PHASE), 0.0);
}

void LoudnessMeter::process(const float* interleaved, uint32_t frames) {
    for (uint32_t frame = 0; frame < frames; ++frame) {
        const double left = static_cast<double>(interleaved[frame * 2]);
        const double right = static_cast<double>(interleaved[frame * 2 + 1]);

        sample_peak_ = std::max(sample_peak_, std::abs(left));
        sample_peak_ = std::max(sample_peak_, std::abs(right));

        // The K-weighting is a filter chain per channel.
        const double weighted_left = highpass_left_.run(shelf_left_.run(left));
        const double weighted_right = highpass_right_.run(shelf_right_.run(right));

        sum_left_ += weighted_left * weighted_left;
        sum_right_ += weighted_right * weighted_right;
        ++block_count_;

        if (block_count_ >= block_frames_) {
            // The mean square of the block, summed over both channels.
            const double energy = (sum_left_ + sum_right_) /
                                  static_cast<double>(block_count_);
            push_block(energy);
            sum_left_ = 0.0;
            sum_right_ = 0.0;
            block_count_ = 0;
        }

        push_frame(left, right);
    }
}

void LoudnessMeter::push_block(double energy) {
    recent_[recent_pos_] = energy;
    recent_pos_ = (recent_pos_ + 1) % static_cast<int>(BLOCKS_PER_WINDOW);
    ++block_count_total_;
    if (block_count_total_ < BLOCKS_PER_WINDOW) return;

    // A gating block covers four consecutive measurement blocks.
    double sum = 0.0;
    for (std::size_t index = 0; index < BLOCKS_PER_WINDOW; ++index) {
        sum += recent_[index];
    }
    window_energies_.push_back(sum / static_cast<double>(BLOCKS_PER_WINDOW));
}

void LoudnessMeter::push_frame(double left, double right) {
    const std::size_t ring = history_left_.size();
    history_left_[history_pos_] = left;
    history_right_[history_pos_] = right;
    history_pos_ = (history_pos_ + 1) % ring;
    ++frames_seen_;

    // The reconstruction needs the frames on both sides of the centre.
    if (frames_seen_ < ring) return;

    const auto newest = static_cast<int64_t>(frames_seen_) - 1;
    const int64_t centre = newest - TAP_HALF;

    for (int phase = 0; phase < OVERSAMPLE_FACTOR; ++phase) {
        double sum_left = 0.0;
        double sum_right = 0.0;
        for (int tap = 0; tap < TAPS_PER_PHASE; ++tap) {
            const int64_t index = centre + TAP_HALF - tap;
            const std::size_t position = static_cast<std::size_t>(
                ((index % static_cast<int64_t>(ring)) + static_cast<int64_t>(ring)) %
                static_cast<int64_t>(ring));
            const double coefficient =
                static_cast<double>(
                    taps_[static_cast<std::size_t>(phase) * TAPS_PER_PHASE +
                          static_cast<std::size_t>(tap)]);
            sum_left += history_left_[position] * coefficient;
            sum_right += history_right_[position] * coefficient;
        }
        true_peak_ = std::max(true_peak_, std::abs(sum_left));
        true_peak_ = std::max(true_peak_, std::abs(sum_right));
    }
}

LoudnessMeasurement LoudnessMeter::finish() const {
    LoudnessMeasurement measurement;
    measurement.has_signal = false;
    measurement.integrated_lufs = SILENCE_LUFS;
    measurement.peak_dbfs = peak_to_dbfs(sample_peak_);
    measurement.true_peak_dbfs = peak_to_dbfs(true_peak_);

    // A file shorter than one gating block carries no measurement.
    if (window_energies_.empty()) return measurement;

    // The absolute gate keeps the blocks above -70 LUFS.
    double absolute_sum = 0.0;
    int absolute_count = 0;
    for (const double energy : window_energies_) {
        if (!(energy > 0.0)) continue;
        const double loudness = LOUDNESS_OFFSET + 10.0 * std::log10(energy);
        if (loudness <= ABSOLUTE_GATE_LUFS) continue;
        absolute_sum += energy;
        ++absolute_count;
    }
    if (absolute_count == 0) return measurement;

    // The relative gate is 10 LU below the mean of the gated blocks.
    const double mean_absolute = absolute_sum / static_cast<double>(absolute_count);
    const double relative_gate = LOUDNESS_OFFSET +
                                 10.0 * std::log10(mean_absolute) -
                                 RELATIVE_GATE_DISTANCE;

    double sum = 0.0;
    int count = 0;
    for (const double energy : window_energies_) {
        if (!(energy > 0.0)) continue;
        const double loudness = LOUDNESS_OFFSET + 10.0 * std::log10(energy);
        if (loudness <= ABSOLUTE_GATE_LUFS) continue;
        if (loudness <= relative_gate) continue;
        sum += energy;
        ++count;
    }
    if (count == 0) return measurement;

    const double integrated = LOUDNESS_OFFSET + 10.0 * std::log10(
        sum / static_cast<double>(count));
    measurement.has_signal = true;
    measurement.integrated_lufs = static_cast<float>(integrated);
    return measurement;
}

} // namespace phairdj
