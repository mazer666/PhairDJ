// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * dsp.cpp — Coefficient calculation for the biquad sections.
 *
 * The formulas are the ones of Robert Bristow-Johnson's "Audio EQ Cookbook"
 * (www.w3.org/TR/audio-eq-cookbook/).  They are evaluated on the control
 * thread or at a low control rate inside the audio callback — never per
 * sample.
 */

#include "dsp.hpp"

#include <algorithm>

namespace phairdj {
namespace {

/** Normalise the coefficients by a0 and store them. */
void store(BiquadCoeffs& out, double b0, double b1, double b2, double a0, double a1, double a2) {
    const double inv = 1.0 / a0;
    out.b0 = b0 * inv;
    out.b1 = b1 * inv;
    out.b2 = b2 * inv;
    out.a1 = a1 * inv;
    out.a2 = a2 * inv;
}

/** Shared trigonometry of the cookbook formulas. */
struct Cookbook {
    double cos_w0;
    double sin_w0;
    double alpha;
};

Cookbook prepare(double sample_rate, double f0, double q) {
    Cookbook cb{};
    const double clamped = std::clamp(f0, 10.0, sample_rate * 0.49);
    const double w0 = 2.0 * 3.14159265358979323846 * clamped / sample_rate;
    cb.cos_w0 = std::cos(w0);
    cb.sin_w0 = std::sin(w0);
    cb.alpha = cb.sin_w0 / (2.0 * std::max(q, 0.05));
    return cb;
}

} // namespace

// ---------------------------------------------------------------------------
// Shelving and peaking sections
// ---------------------------------------------------------------------------

void Biquad::set_low_shelf(double sample_rate, double f0, double gain_db, double q) {
    const Cookbook cb = prepare(sample_rate, f0, q);
    const double a = std::pow(10.0, gain_db / 40.0);
    const double sqrt_a = std::sqrt(a);
    const double two_sqrt_a_alpha = 2.0 * sqrt_a * cb.alpha;

    store(c_,
          a * ((a + 1.0) - (a - 1.0) * cb.cos_w0 + two_sqrt_a_alpha),
          2.0 * a * ((a - 1.0) - (a + 1.0) * cb.cos_w0),
          a * ((a + 1.0) - (a - 1.0) * cb.cos_w0 - two_sqrt_a_alpha),
          (a + 1.0) + (a - 1.0) * cb.cos_w0 + two_sqrt_a_alpha,
          -2.0 * ((a - 1.0) + (a + 1.0) * cb.cos_w0),
          (a + 1.0) + (a - 1.0) * cb.cos_w0 - two_sqrt_a_alpha);
}

void Biquad::set_peak(double sample_rate, double f0, double gain_db, double q) {
    const Cookbook cb = prepare(sample_rate, f0, q);
    const double a = std::pow(10.0, gain_db / 40.0);

    store(c_,
          1.0 + cb.alpha * a,
          -2.0 * cb.cos_w0,
          1.0 - cb.alpha * a,
          1.0 + cb.alpha / a,
          -2.0 * cb.cos_w0,
          1.0 - cb.alpha / a);
}

void Biquad::set_high_shelf(double sample_rate, double f0, double gain_db, double q) {
    const Cookbook cb = prepare(sample_rate, f0, q);
    const double a = std::pow(10.0, gain_db / 40.0);
    const double sqrt_a = std::sqrt(a);
    const double two_sqrt_a_alpha = 2.0 * sqrt_a * cb.alpha;

    store(c_,
          a * ((a + 1.0) + (a - 1.0) * cb.cos_w0 + two_sqrt_a_alpha),
          -2.0 * a * ((a - 1.0) + (a + 1.0) * cb.cos_w0),
          a * ((a + 1.0) + (a - 1.0) * cb.cos_w0 - two_sqrt_a_alpha),
          (a + 1.0) - (a - 1.0) * cb.cos_w0 + two_sqrt_a_alpha,
          2.0 * ((a - 1.0) - (a + 1.0) * cb.cos_w0),
          (a + 1.0) - (a - 1.0) * cb.cos_w0 - two_sqrt_a_alpha);
}

// ---------------------------------------------------------------------------
// Filter sections
// ---------------------------------------------------------------------------

void Biquad::set_lowpass(double sample_rate, double f0, double q) {
    const Cookbook cb = prepare(sample_rate, f0, q);
    const double b0 = (1.0 - cb.cos_w0) * 0.5;
    const double b1 = 1.0 - cb.cos_w0;

    store(c_,
          b0,
          b1,
          b0,
          1.0 + cb.alpha,
          -2.0 * cb.cos_w0,
          1.0 - cb.alpha);
}

void Biquad::set_highpass(double sample_rate, double f0, double q) {
    const Cookbook cb = prepare(sample_rate, f0, q);
    const double b0 = (1.0 + cb.cos_w0) * 0.5;
    const double b1 = -(1.0 + cb.cos_w0);

    store(c_,
          b0,
          b1,
          b0,
          1.0 + cb.alpha,
          -2.0 * cb.cos_w0,
          1.0 - cb.alpha);
}

} // namespace phairdj
