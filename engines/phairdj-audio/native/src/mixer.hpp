// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * mixer.hpp — Master mixer: sums decks, applies crossfader, brick-wall limiter.
 *
 * Called from the audio callback once per buffer.  Fully realtime-safe:
 * all parameters are read from atomics, no allocation, no I/O.
 *
 * Every continuous parameter (crossfader, master gain) is ramped per sample
 * (MIXER-006), so a step change never produces a discontinuity.  The panic
 * mute zeroes the master output immediately and is released with a ramp.
 */

#pragma once

#include "deck.hpp"
#include "dsp.hpp"
#include "engine_defaults.hpp"
#include "limiter.hpp"

#include <algorithm>
#include <array>
#include <atomic>
#include <cstdint>

namespace phairdj {

constexpr int MAX_DECKS = 2;

/**
 * Master mixer.
 *
 * Holds references to the two decks.  The audio callback calls
 * process_block() to produce the final output buffer.
 */
class Mixer {
public:
    explicit Mixer(std::array<Deck*, MAX_DECKS> decks);

    /**
     * Prepare the mixer for a stream.
     *
     * @param sample_rate   Output sample rate in Hz.
     * @param smoothing_ms  Ramp time of the crossfader and the master gain.
     */
    void configure(double sample_rate, double smoothing_ms) noexcept;

    /** Change the ramp time of the crossfader and the master gain. */
    void set_smoothing_ms(double smoothing_ms) noexcept;

    // ------------------------------------------------------------------
    // Realtime-safe setters
    // ------------------------------------------------------------------

    /** Master output gain (0–1.5). */
    void set_master_gain(float v) noexcept {
        master_gain_.store(std::clamp(v, 0.0f, defaults::MASTER_MAX_GAIN));
    }

    /**
     * Crossfader position (0.0 = only Deck A, 1.0 = only Deck B).
     * Uses an equal-power law so the perceived volume stays constant.
     */
    void set_crossfader(float v) noexcept {
        crossfader_.store(std::clamp(v, 0.0f, 1.0f));
    }

    /** Engage or release the panic mute (MIXER-007). */
    void set_panic_mute(bool muted) noexcept {
        panic_mute_.store(muted, std::memory_order_relaxed);
    }

    /** True while the panic mute is engaged. */
    bool is_panic_muted() const noexcept {
        return panic_mute_.load(std::memory_order_relaxed);
    }

    // ------------------------------------------------------------------
    // Audio callback
    // ------------------------------------------------------------------

    /**
     * Mix all decks into `out` (interleaved stereo, `frames` frames).
     *
     * Clears `out` first.  Applies crossfader, master gain, and a
     * brick-wall limiter at -0.3 dBFS true peak.  The panic mute zeroes the
     * output after the limiter.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void process_block(float* out, uint32_t frames) noexcept;

    // ------------------------------------------------------------------
    // Meters
    // ------------------------------------------------------------------

    /** Peak level of the master output (after limiter and panic mute). */
    float master_peak_left()  const noexcept { return peak_left_.load(std::memory_order_relaxed);  }
    float master_peak_right() const noexcept { return peak_right_.load(std::memory_order_relaxed); }

private:
    /** Equal-power crossfader gain for one side (0=left, 1=right). */
    static float xfade_gain(float pos, int side) noexcept;

    std::array<Deck*, MAX_DECKS> decks_;
    std::atomic<float>           crossfader_{0.5f};
    std::atomic<float>           master_gain_{1.0f};
    std::atomic<bool>            panic_mute_{false};

    // Ramp state — only touched by the audio callback.
    std::atomic<double>          sample_rate_{44100.0};
    std::atomic<float>           smoothing_coef_{0.002f};
    float                        smoothed_cross_a_{0.70710678f};
    float                        smoothed_cross_b_{0.70710678f};
    float                        smoothed_master_{1.0f};

    // Master meter — the reading is taken after the panic mute.
    PeakMeter                    meter_left_;
    PeakMeter                    meter_right_;
    std::atomic<float>           peak_left_{0.0f};
    std::atomic<float>           peak_right_{0.0f};

    // Smooth peak limiter (MIXER-005) — the last stage before the mute.
    PeakLimiter                  limiter_;

    // Per-deck scratch buffers (no alloc in callback).
    static constexpr uint32_t SCRATCH = defaults::MAX_BLOCK_FRAMES;
    float deck_buf_[MAX_DECKS][SCRATCH * 2]{};
};

} // namespace phairdj
