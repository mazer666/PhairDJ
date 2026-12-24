// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * dsp.hpp — Realtime-safe DSP primitives.
 *
 * Everything in this header runs inside the audio callback.  Therefore:
 *   - no allocation, no locks, no syscalls, no exceptions;
 *   - the filter state lives in the object, not on the heap;
 *   - every setter is a plain store, the caller decides when to apply it.
 *
 * The biquad follows Robert Bristow-Johnson's "Audio EQ Cookbook"
 * (direct form II transposed), the meter is a decaying peak follower.
 */

#pragma once

#include <atomic>
#include <cmath>
#include <cstdint>

namespace phairdj {

/** Normalised biquad coefficients (a0 is divided out). */
struct BiquadCoeffs {
    double b0{1.0};
    double b1{0.0};
    double b2{0.0};
    double a1{0.0};
    double a2{0.0};
};

/**
 * Second-order section with direct-form-II-transposed processing.
 *
 * The coefficient setters follow the RBJ cookbook and are never called from
 * the audio callback with a changing frequency; the deck chain calls them at
 * a low control rate (see `defaults::COEFF_UPDATE_FRAMES`).
 */
class Biquad {
public:
    /** Low-shelf section: below `f0` the gain approaches `gain_db`. */
    void set_low_shelf(double sample_rate, double f0, double gain_db, double q);

    /** Peaking section: centred on `f0`. */
    void set_peak(double sample_rate, double f0, double gain_db, double q);

    /** High-shelf section: above `f0` the gain approaches `gain_db`. */
    void set_high_shelf(double sample_rate, double f0, double gain_db, double q);

    /** Second-order low-pass section. */
    void set_lowpass(double sample_rate, double f0, double q);

    /** Second-order high-pass section. */
    void set_highpass(double sample_rate, double f0, double q);

    /** Clear the filter state (used when a section becomes inactive). */
    void reset() noexcept {
        z1_ = 0.0;
        z2_ = 0.0;
    }

    /** Process one sample.  Realtime-safe: no allocation, no branches on state. */
    float process(float x) noexcept {
        const double in = static_cast<double>(x);
        const double out = c_.b0 * in + z1_;
        z1_ = c_.b1 * in - c_.a1 * out + z2_;
        z2_ = c_.b2 * in - c_.a2 * out;
        return static_cast<float>(out);
    }

    const BiquadCoeffs& coeffs() const noexcept { return c_; }

private:
    BiquadCoeffs c_{};
    double z1_{0.0};
    double z2_{0.0};
};

/**
 * One-pole smoothing coefficient for a ramp of `seconds`.
 *
 * `coef` is the fraction of the remaining distance that is closed per
 * sample, so the value reaches 63 % of the target after `seconds`.
 */
inline double smoothing_coefficient(double seconds, double sample_rate) noexcept {
    if (seconds <= 0.0 || sample_rate <= 0.0) return 1.0;
    return 1.0 - std::exp(-1.0 / (seconds * sample_rate));
}

/** Advance a smoothed value one step towards `target`. */
inline float smooth_step(float current, float target, double coef) noexcept {
    return current + (target - current) * static_cast<float>(coef);
}

/**
 * Smoothstep curve between 0.0 and 1.0.
 *
 * The result is 0.0 for x ≤ 0, 1.0 for x ≥ 1 and rises smoothly in between
 * (the first derivative is zero at both ends).  It is used to shape the
 * crossfader curve, so that a cut never changes the slope abruptly.
 */
inline float smoothstep01(float x) noexcept {
    if (x <= 0.0f) return 0.0f;
    if (x >= 1.0f) return 1.0f;
    return x * x * (3.0f - 2.0f * x);
}

/** Convert a linear gain to decibels, clamped to the usable range. */
inline double linear_to_db(double linear) noexcept {
    if (linear <= 1e-6) return -80.0;
    return 20.0 * std::log10(linear);
}

/** Convert decibels to a linear gain. */
inline double db_to_linear(double db) noexcept {
    return std::pow(10.0, db / 20.0);
}

/**
 * Peak follower with an exponential decay.
 *
 * The decay is defined per second and converted to a per-sample factor, so
 * the reading does not depend on the size of the audio buffer.
 */
class PeakMeter {
public:
    /**
     * Configure the decay.  `db_per_second` is usually negative-free (20 dB/s).
     *
     * The decay is stored atomically, so the control thread may reconfigure
     * the meter while the audio callback reads it.
     */
    void set_decay(double db_per_second, double sample_rate) noexcept {
        if (sample_rate <= 0.0) {
            decay_.store(1.0);
            return;
        }
        decay_.store(std::pow(10.0, -db_per_second / 20.0 / sample_rate));
    }

    /** Feed one sample and return the current peak. */
    float process(float x) noexcept {
        const float a = std::fabs(x);
        const float decay = static_cast<float>(decay_.load(std::memory_order_relaxed));
        peak_ = (a > peak_ * decay) ? a : peak_ * decay;
        return peak_;
    }

    float value() const noexcept { return peak_; }

    void reset() noexcept { peak_ = 0.0f; }

private:
    float peak_{0.0f};
    std::atomic<double> decay_{1.0};
};

} // namespace phairdj
