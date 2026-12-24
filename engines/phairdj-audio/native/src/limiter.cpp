// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * limiter.cpp — Smooth stereo-linked peak limiter.
 */

#include "limiter.hpp"

#include <cmath>

namespace phairdj {

namespace {

/** Per-sample smoothing coefficient of a one-pole filter with time `ms`. */
float time_coefficient(double ms, double sample_rate) noexcept {
    if (ms <= 0.0 || sample_rate <= 0.0) return 1.0f;
    const double samples = (ms / 1000.0) * sample_rate;
    if (samples <= 0.0) return 1.0f;
    return static_cast<float>(1.0 - std::exp(-1.0 / samples));
}

} // namespace

void PeakLimiter::configure(double sample_rate) noexcept {
    const double rate = (sample_rate > 0.0) ? sample_rate : 44100.0;
    ceiling_ = defaults::LIMITER_CEILING;
    knee_    = defaults::LIMITER_CEILING * defaults::LIMITER_KNEE_RATIO;
    envelope_release_ =
        time_coefficient(defaults::LIMITER_ENVELOPE_RELEASE_MS, rate);
    attack_ = time_coefficient(defaults::LIMITER_ATTACK_MS, rate);
    gain_release_ =
        time_coefficient(defaults::LIMITER_GAIN_RELEASE_MS, rate);
    reset();
}

void PeakLimiter::reset() noexcept {
    envelope_ = 0.0f;
    gain_     = 1.0f;
}

float PeakLimiter::soft_ceiling(float x, float ceiling, float knee) noexcept {
    const float magnitude = std::fabs(x);
    if (magnitude <= knee) return x;

    // t is 0 at the knee and grows without bound.
    const float span = ceiling - knee;
    const float t    = (magnitude - knee) / span;
    // tanh approaches 1 asymptotically, so the result stays strictly below
    // the ceiling and never flattens into a hard-clipped plateau.
    const float shaped = knee + span * std::tanh(t);
    return std::copysign(shaped, x);
}

void PeakLimiter::process(float* buf, uint32_t frames) noexcept {
    for (uint32_t i = 0; i < frames; ++i) {
        const uint32_t idx = i * 2;
        float left  = buf[idx];
        float right = buf[idx + 1];

        // 1. Peak envelope: instant attack, exponential release.
        const float magnitude = std::max(std::fabs(left), std::fabs(right));
        envelope_ = std::max(magnitude, envelope_ * (1.0f - envelope_release_));

        // 2. Gain reduction towards the ceiling.
        const float target =
            (envelope_ > ceiling_) ? (ceiling_ / envelope_) : 1.0f;
        if (target < gain_) {
            gain_ += (target - gain_) * attack_;
        } else {
            gain_ += (target - gain_) * gain_release_;
        }

        left  *= gain_;
        right *= gain_;

        // 3. Smooth ceiling — the guarantee that the output stays below
        //    the ceiling without a hard-clipped flat top.
        left  = soft_ceiling(left, ceiling_, knee_);
        right = soft_ceiling(right, ceiling_, knee_);

        buf[idx]     = left;
        buf[idx + 1] = right;
    }
}

} // namespace phairdj
