// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck_chain.cpp — Per-deck processing chain (equaliser, filter, fader).
 */

#include "deck_chain.hpp"

#include "engine_defaults.hpp"

#include <algorithm>
#include <cmath>

namespace phairdj {

namespace {

/** Amounts closer to zero than this count as "filter bypassed". */
constexpr float FILTER_BYPASS_EPSILON = 1e-4f;

} // namespace

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

DeckChain::DeckChain() {
    trim_target_.store(defaults::TRIM_DEFAULT);
    for (int band = 0; band < EQ_BAND_COUNT; ++band) {
        eq_gain_[band].store(defaults::EQ_UNITY_GAIN);
        eq_kill_[band].store(false);
    }
    filter_amount_.store(0.0f);
    filter_q_.store(defaults::FILTER_DEFAULT_Q);
    fader_gain_.store(1.0f);
    configure(44100.0, defaults::SMOOTHING_MS);
}

void DeckChain::configure(double sample_rate, double smoothing_ms) noexcept {
    sample_rate_.store((sample_rate > 0.0) ? sample_rate : 44100.0,
                       std::memory_order_relaxed);
    const double clamped_ms =
        std::clamp(smoothing_ms, defaults::SMOOTHING_MIN_MS, defaults::SMOOTHING_MAX_MS);
    smoothing_coef_.store(
        static_cast<float>(smoothing_coefficient(
            clamped_ms / 1000.0, sample_rate_.load(std::memory_order_relaxed))),
        std::memory_order_relaxed);

    meter_left_.set_decay(defaults::METER_DECAY_DB_PER_SEC, sample_rate_);
    meter_right_.set_decay(defaults::METER_DECAY_DB_PER_SEC, sample_rate_);

    // The effects follow the stream as well; the method sizes the reverb
    // network and therefore belongs to the control thread.
    fx_.configure(sample_rate_, clamped_ms);

    // The biquad coefficients are recalculated by the audio callback at
    // `defaults::COEFF_UPDATE_FRAMES` intervals; the control thread must not
    // write them, because the callback reads them concurrently.
}

void DeckChain::set_smoothing_ms(double smoothing_ms) noexcept {
    const double clamped_ms =
        std::clamp(smoothing_ms, defaults::SMOOTHING_MIN_MS, defaults::SMOOTHING_MAX_MS);
    smoothing_coef_.store(
        static_cast<float>(smoothing_coefficient(clamped_ms / 1000.0,
                                                sample_rate_.load(std::memory_order_relaxed))),
        std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Control API
// ---------------------------------------------------------------------------

void DeckChain::set_trim(float linear_gain) noexcept {
    // A value that is not a number would poison the ramp, so it is ignored
    // and the current trim stays in place.
    if (!std::isfinite(linear_gain)) return;
    trim_target_.store(std::clamp(linear_gain, defaults::TRIM_MIN, defaults::TRIM_MAX));
}

void DeckChain::set_eq_gain(int band, float linear_gain) noexcept {
    if (band < 0 || band >= EQ_BAND_COUNT) return;
    eq_gain_[band].store(std::clamp(linear_gain, 0.0f, defaults::EQ_MAX_LINEAR_GAIN));
}

void DeckChain::set_eq_kill(int band, bool killed) noexcept {
    if (band < 0 || band >= EQ_BAND_COUNT) return;
    eq_kill_[band].store(killed);
}

void DeckChain::set_filter_amount(float amount) noexcept {
    filter_amount_.store(std::clamp(amount, -1.0f, 1.0f));
}

void DeckChain::set_filter_resonance(double q) noexcept {
    filter_q_.store(std::clamp(q, defaults::FILTER_MIN_Q, defaults::FILTER_MAX_Q));
}

void DeckChain::set_fader_gain(float gain) noexcept {
    fader_gain_.store(std::clamp(gain, 0.0f, defaults::FADER_MAX_GAIN));
}

// ---------------------------------------------------------------------------
// DJ effects
// ---------------------------------------------------------------------------

void DeckChain::set_fx_echo(float wet, float feedback, float delay_ms) noexcept {
    fx_.set_echo_wet(wet);
    fx_.set_echo_feedback(feedback);
    fx_.set_echo_delay_ms(delay_ms);
}

void DeckChain::set_fx_reverb(float wet, float decay) noexcept {
    fx_.set_reverb_wet(wet);
    fx_.set_reverb_decay(decay);
}

float DeckChain::fx_echo_wet() const noexcept {
    return fx_.echo_wet();
}

void DeckChain::set_fx_flanger(float wet, float rate_hz, float depth, float feedback) noexcept {
    fx_.set_flanger_wet(wet);
    fx_.set_flanger_rate_hz(rate_hz);
    fx_.set_flanger_depth(depth);
    fx_.set_flanger_feedback(feedback);
}

void DeckChain::set_fx_phaser(float wet, float rate_hz, float depth, float feedback) noexcept {
    fx_.set_phaser_wet(wet);
    fx_.set_phaser_rate_hz(rate_hz);
    fx_.set_phaser_depth(depth);
    fx_.set_phaser_feedback(feedback);
}

float DeckChain::fx_reverb_wet() const noexcept {
    return fx_.reverb_wet();
}

float DeckChain::fx_flanger_wet() const noexcept {
    return fx_.flanger_wet();
}

float DeckChain::fx_phaser_wet() const noexcept {
    return fx_.phaser_wet();
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

float DeckChain::trim() const noexcept {
    return trim_target_.load(std::memory_order_relaxed);
}

float DeckChain::eq_gain(int band) const noexcept {
    if (band < 0 || band >= EQ_BAND_COUNT) return 0.0f;
    if (eq_kill_[band].load(std::memory_order_relaxed)) return 0.0f;
    return eq_gain_[band].load(std::memory_order_relaxed);
}

bool DeckChain::eq_kill(int band) const noexcept {
    if (band < 0 || band >= EQ_BAND_COUNT) return false;
    return eq_kill_[band].load(std::memory_order_relaxed);
}

float DeckChain::filter_amount() const noexcept {
    return filter_amount_.load(std::memory_order_relaxed);
}

float DeckChain::filter_cutoff() const noexcept {
    const float amount = filter_amount();
    if (amount < -FILTER_BYPASS_EPSILON) {
        return static_cast<float>(lowpass_cutoff(-static_cast<double>(amount)));
    }
    if (amount > FILTER_BYPASS_EPSILON) {
        return static_cast<float>(highpass_cutoff(static_cast<double>(amount)));
    }
    return 0.0f;
}

double DeckChain::filter_resonance() const noexcept {
    return filter_q_.load(std::memory_order_relaxed);
}

float DeckChain::fader_gain() const noexcept {
    return fader_gain_.load(std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Audio callback
// ---------------------------------------------------------------------------

void DeckChain::process(float* interleaved, uint32_t frames, float* pre_fader_out) noexcept {
    if (interleaved == nullptr || frames == 0) return;

    // Targets are sampled once per block; the ramp itself runs per sample.
    const float target_trim = trim_target_.load(std::memory_order_relaxed);
    const float target_eq_low =
        eq_kill_[EQ_BAND_LOW].load(std::memory_order_relaxed)
            ? 0.0f
            : eq_gain_[EQ_BAND_LOW].load(std::memory_order_relaxed);
    const float target_eq_mid =
        eq_kill_[EQ_BAND_MID].load(std::memory_order_relaxed)
            ? 0.0f
            : eq_gain_[EQ_BAND_MID].load(std::memory_order_relaxed);
    const float target_eq_high =
        eq_kill_[EQ_BAND_HIGH].load(std::memory_order_relaxed)
            ? 0.0f
            : eq_gain_[EQ_BAND_HIGH].load(std::memory_order_relaxed);
    const float target_filter = filter_amount_.load(std::memory_order_relaxed);

    const float coef = smoothing_coef_.load(std::memory_order_relaxed);

    // --- equaliser and channel filter ---------------------------------
    for (uint32_t i = 0; i < frames; ++i) {
        smoothed_trim_ = smooth_step(smoothed_trim_, target_trim, coef);
        smoothed_eq_[EQ_BAND_LOW] =
            smooth_step(smoothed_eq_[EQ_BAND_LOW], target_eq_low, coef);
        smoothed_eq_[EQ_BAND_MID] =
            smooth_step(smoothed_eq_[EQ_BAND_MID], target_eq_mid, coef);
        smoothed_eq_[EQ_BAND_HIGH] =
            smooth_step(smoothed_eq_[EQ_BAND_HIGH], target_eq_high, coef);
        smoothed_filter_ = smooth_step(smoothed_filter_, target_filter, coef);

        if (--coeff_counter_ == 0) {
            update_coefficients();
            coeff_counter_ = defaults::COEFF_UPDATE_FRAMES;
        }

        // The channel trim is the gain of the whole deck.  It is applied
        // first, so the equaliser, the filter and the effects all work on
        // the trimmed signal and the pre-fader tap carries the trim as
        // well.
        const float trim = smoothed_trim_;
        float left  = interleaved[i * 2]     * trim;
        float right = interleaved[i * 2 + 1] * trim;

        left = eq_biquads_[EQ_BAND_LOW][0].process(left);
        right = eq_biquads_[EQ_BAND_LOW][1].process(right);
        left = eq_biquads_[EQ_BAND_MID][0].process(left);
        right = eq_biquads_[EQ_BAND_MID][1].process(right);
        left = eq_biquads_[EQ_BAND_HIGH][0].process(left);
        right = eq_biquads_[EQ_BAND_HIGH][1].process(right);

        if (active_filter_ == 0) {
            left = lowpass_biquad_[0].process(left);
            right = lowpass_biquad_[1].process(right);
        } else if (active_filter_ == 1) {
            left = highpass_biquad_[0].process(left);
            right = highpass_biquad_[1].process(right);
        }

        interleaved[i * 2]     = left;
        interleaved[i * 2 + 1] = right;
    }

    // --- DJ effects ----------------------------------------------------
    // The effects sit behind the equaliser and the filter and in front of the
    // channel fader, so the cue bus and the master output both carry them.
    fx_.process(interleaved, frames);

    // --- channel fader, pre-fader tap and meters -----------------------
    const float target_fader = fader_gain_.load(std::memory_order_relaxed);

    for (uint32_t i = 0; i < frames; ++i) {
        smoothed_fader_ = smooth_step(smoothed_fader_, target_fader, coef);

        float left  = interleaved[i * 2];
        float right = interleaved[i * 2 + 1];

        // The pre-fader tap is taken before the channel fader is applied, so
        // the cue bus keeps hearing a deck whose fader is closed.
        if (pre_fader_out != nullptr) {
            pre_fader_out[i * 2]     = left;
            pre_fader_out[i * 2 + 1] = right;
        }

        const float gain = smoothed_fader_;
        left *= gain;
        right *= gain;

        interleaved[i * 2]     = left;
        interleaved[i * 2 + 1] = right;

        meter_left_.process(left);
        meter_right_.process(right);
    }

    peak_left_.store(meter_left_.value(), std::memory_order_relaxed);
    peak_right_.store(meter_right_.value(), std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

void DeckChain::update_coefficients() noexcept {
    const double fs = sample_rate_.load(std::memory_order_relaxed);

    for (int ch = 0; ch < 2; ++ch) {
        eq_biquads_[EQ_BAND_LOW][ch].set_low_shelf(
            fs, defaults::EQ_LOW_HZ, linear_to_db(smoothed_eq_[EQ_BAND_LOW]), defaults::EQ_SHELF_Q);
        eq_biquads_[EQ_BAND_MID][ch].set_peak(
            fs, defaults::EQ_MID_HZ, linear_to_db(smoothed_eq_[EQ_BAND_MID]), defaults::EQ_MID_Q);
        eq_biquads_[EQ_BAND_HIGH][ch].set_high_shelf(
            fs, defaults::EQ_HIGH_HZ, linear_to_db(smoothed_eq_[EQ_BAND_HIGH]), defaults::EQ_SHELF_Q);
    }

    const float amount = smoothed_filter_;
    const double q = filter_q_.load(std::memory_order_relaxed);

    int section = -1;
    if (amount < -FILTER_BYPASS_EPSILON) {
        section = 0;
        const double cutoff = lowpass_cutoff(-static_cast<double>(amount));
        for (int ch = 0; ch < 2; ++ch) lowpass_biquad_[ch].set_lowpass(fs, cutoff, q);
    } else if (amount > FILTER_BYPASS_EPSILON) {
        section = 1;
        const double cutoff = highpass_cutoff(static_cast<double>(amount));
        for (int ch = 0; ch < 2; ++ch) highpass_biquad_[ch].set_highpass(fs, cutoff, q);
    }

    if (section != active_filter_) {
        // A section that becomes active starts from a clean state; the
        // section that is left behind is cleared as well, so re-activating it
        // later does not replay stale filter energy.
        for (int ch = 0; ch < 2; ++ch) {
            if (section == 0 || active_filter_ == 0) lowpass_biquad_[ch].reset();
            if (section == 1 || active_filter_ == 1) highpass_biquad_[ch].reset();
        }
        active_filter_ = section;
    }
}

double DeckChain::lowpass_cutoff(double sweep) noexcept {
    return defaults::FILTER_MAX_HZ *
           std::pow(defaults::FILTER_MIN_HZ / defaults::FILTER_MAX_HZ, sweep);
}

double DeckChain::highpass_cutoff(double sweep) noexcept {
    return defaults::FILTER_HP_MIN_HZ *
           std::pow(defaults::FILTER_MAX_HZ / defaults::FILTER_HP_MIN_HZ, sweep);
}

float DeckChain::peak_left() const noexcept {
    return peak_left_.load(std::memory_order_relaxed);
}

float DeckChain::peak_right() const noexcept {
    return peak_right_.load(std::memory_order_relaxed);
}

void DeckChain::reset_meters() noexcept {
    meter_left_.reset();
    meter_right_.reset();
    peak_left_.store(0.0f, std::memory_order_relaxed);
    peak_right_.store(0.0f, std::memory_order_relaxed);
}

} // namespace phairdj
