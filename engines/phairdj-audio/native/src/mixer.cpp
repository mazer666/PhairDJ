// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * mixer.cpp — Master mixer implementation.
 */

#include "mixer.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace phairdj {

Mixer::Mixer(std::array<Deck*, MAX_DECKS> decks)
    : decks_(decks)
{
    configure(44100.0, defaults::SMOOTHING_MS);
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

void Mixer::configure(double sample_rate, double smoothing_ms) noexcept {
    const double rate = (sample_rate > 0.0) ? sample_rate : 44100.0;
    sample_rate_.store(rate, std::memory_order_relaxed);

    const double clamped_ms =
        std::clamp(smoothing_ms, defaults::SMOOTHING_MIN_MS, defaults::SMOOTHING_MAX_MS);
    smoothing_coef_.store(
        static_cast<float>(smoothing_coefficient(clamped_ms / 1000.0, rate)),
        std::memory_order_relaxed);

    meter_left_.set_decay(defaults::METER_DECAY_DB_PER_SEC, rate);
    meter_right_.set_decay(defaults::METER_DECAY_DB_PER_SEC, rate);
}

void Mixer::set_smoothing_ms(double smoothing_ms) noexcept {
    const double clamped_ms =
        std::clamp(smoothing_ms, defaults::SMOOTHING_MIN_MS, defaults::SMOOTHING_MAX_MS);
    smoothing_coef_.store(
        static_cast<float>(smoothing_coefficient(
            clamped_ms / 1000.0, sample_rate_.load(std::memory_order_relaxed))),
        std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// process_block  (realtime-safe)
// ---------------------------------------------------------------------------

void Mixer::process_block(float* out, uint32_t frames) noexcept {
    // Zero the output buffer first.
    std::memset(out, 0, static_cast<std::size_t>(frames) * 2 * sizeof(float));

    const float xf = crossfader_.load(std::memory_order_relaxed);
    const float target_a = xfade_gain(xf, 0);
    const float target_b = xfade_gain(xf, 1);
    const float target_master = master_gain_.load(std::memory_order_relaxed);
    const bool muted = panic_mute_.load(std::memory_order_relaxed);
    const float coef = smoothing_coef_.load(std::memory_order_relaxed);

    const uint32_t safe_frames = std::min(frames, SCRATCH);

    // Let the decks fill their scratch buffers.
    for (int d = 0; d < MAX_DECKS; ++d) {
        if (!decks_[d]) continue;
        std::memset(deck_buf_[d], 0,
                    static_cast<std::size_t>(safe_frames) * 2 * sizeof(float));
        decks_[d]->mix_into(deck_buf_[d], safe_frames);
    }

    // Crossfader and master gain are ramped per sample (MIXER-006).
    float gain_a = smoothed_cross_a_;
    float gain_b = smoothed_cross_b_;
    float gain_master = smoothed_master_;

    for (uint32_t i = 0; i < frames; ++i) {
        gain_a = smooth_step(gain_a, target_a, coef);
        gain_b = smooth_step(gain_b, target_b, coef);
        if (muted) {
            // The panic mute zeroes the output immediately; the master ramp
            // restarts from zero when it is released.
            gain_master = 0.0f;
        } else {
            gain_master = smooth_step(gain_master, target_master, coef);
        }

        if (i >= safe_frames) continue;

        for (int d = 0; d < MAX_DECKS; ++d) {
            if (!decks_[d]) continue;
            const float deck_gain = (d == 0) ? gain_a : gain_b;
            const uint32_t idx = i * 2;
            out[idx]     += deck_buf_[d][idx]     * deck_gain * gain_master;
            out[idx + 1] += deck_buf_[d][idx + 1] * deck_gain * gain_master;
        }
    }

    smoothed_cross_a_ = gain_a;
    smoothed_cross_b_ = gain_b;
    smoothed_master_ = gain_master;

    // Brick-wall limiter at -0.3 dBFS — the last stage before the mute.
    limit(out, frames * 2, defaults::LIMITER_CEILING);

    // The master meter reads the signal after the panic mute.
    for (uint32_t i = 0; i < frames; ++i) {
        meter_left_.process(out[i * 2]);
        meter_right_.process(out[i * 2 + 1]);
    }
    peak_left_.store(meter_left_.value(), std::memory_order_relaxed);
    peak_right_.store(meter_right_.value(), std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

float Mixer::xfade_gain(float pos, int side) noexcept {
    // Equal-power law: deck A = cos(pos * π/2), deck B = sin(pos * π/2).
    // Evaluated at 0 → A=1,B=0; at 0.5 → A≈0.707,B≈0.707; at 1 → A=0,B=1.
    constexpr float HALF_PI = 1.5707963267948966f;
    if (side == 0) return std::cos(pos * HALF_PI);
    return std::sin(pos * HALF_PI);
}

void Mixer::limit(float* buf, uint32_t samples, float ceil) noexcept {
    for (uint32_t i = 0; i < samples; ++i) {
        if (buf[i] >  ceil) buf[i] =  ceil;
        if (buf[i] < -ceil) buf[i] = -ceil;
    }
}

} // namespace phairdj
