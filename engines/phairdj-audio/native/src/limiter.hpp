// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * limiter.hpp — Smooth stereo-linked peak limiter.
 *
 * Replaces the former brick-wall hard clipper: instead of cutting the
 * waveform flat at the ceiling, the limiter follows a peak envelope and
 * reduces the gain towards the ceiling with a fast attack and a smooth
 * release, so an overdriven signal keeps its shape.
 *
 * Realtime-safety guarantee:
 *   - No allocation, no lock, no I/O, no system call.
 *   - All state lives in the object; every coefficient is computed once in
 *     configure().
 *   - The limiter is stereo-linked (one envelope, one gain for both
 *     channels), so the stereo image is preserved.
 *
 * Signal path per sample:
 *   1. Peak envelope with an instant attack and an exponential release.
 *   2. Gain reduction towards `ceiling / envelope`, smoothed with a fast
 *      attack and a slow release.
 *   3. A C1-continuous soft knee that guarantees the output never exceeds
 *      the ceiling — the safety net of the last stage.
 */

#pragma once

#include "engine_defaults.hpp"

#include <algorithm>
#include <cmath>
#include <cstdint>

namespace phairdj {

class PeakLimiter {
public:
    PeakLimiter() = default;

    /**
     * Prepare the limiter for a stream.
     *
     * @param sample_rate  Output sample rate in Hz.
     */
    void configure(double sample_rate) noexcept;

    /**
     * Limit an interleaved stereo buffer in place.
     *
     * Realtime-safe: no allocation, no lock, no I/O.
     */
    void process(float* buf, uint32_t frames) noexcept;

    /** Reset the envelope and the gain (used when the stream restarts). */
    void reset() noexcept;

    /** The current gain reduction factor (1.0 = no reduction). */
    float gain() const noexcept { return gain_; }

    /** The current peak envelope. */
    float envelope() const noexcept { return envelope_; }

private:
    /**
     * Smooth ceiling: linear below the knee, asymptotically approaching the
     * ceiling above it.  The curve is continuous and has the same slope at
     * the knee, so it introduces no discontinuity and never a flat top.
     */
    static float soft_ceiling(float x, float ceiling, float knee) noexcept;

    float envelope_{0.0f};        ///< Peak envelope (instant attack).
    float gain_{1.0f};           ///< Gain reduction factor.
    float ceiling_{defaults::LIMITER_CEILING};
    float knee_{defaults::LIMITER_CEILING * defaults::LIMITER_KNEE_RATIO};
    float envelope_release_{0.99f};   ///< Per-sample envelope release.
    float attack_{0.5f};              ///< Per-sample gain attack.
    float gain_release_{0.01f};       ///< Per-sample gain release.
};

} // namespace phairdj
