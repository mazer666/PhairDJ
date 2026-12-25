// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck_chain.hpp — Per-deck processing chain.
 *
 * The chain sits behind the decoder and in front of the crossfader:
 *
 *     stems -> channel trim -> equaliser (low, mid, high) -> channel filter
 *           -> DJ effects (echo, reverb) -> channel fader
 *
 * The channel trim is the gain of the whole deck: it scales the deck output
 * and the pre-fader tap of the cue bus alike, because it sits in front of
 * the tap.
 *
 * All setters are atomic stores and may be called from the control thread
 * while the audio callback is running.  `process()` is called from the audio
 * callback only and is realtime-safe: no allocation, no lock, no syscall.
 *
 * Every continuous parameter is ramped (MIXER-006).  The ramp is a one-pole
 * filter, so the value approaches the target exponentially and never
 * overshoots it.
 */

#pragma once

#include "dsp.hpp"
#include "engine_defaults.hpp"
#include "fx.hpp"

#include <atomic>
#include <cstdint>

namespace phairdj {

/** Index of the three equaliser bands. */
enum EqBandIndex : int {
    EQ_BAND_LOW = 0,
    EQ_BAND_MID = 1,
    EQ_BAND_HIGH = 2,
    EQ_BAND_COUNT = 3
};

class DeckChain {
public:
    DeckChain();

    /**
     * Prepare the chain for a stream.
     *
     * @param sample_rate   Output sample rate in Hz.
     * @param smoothing_ms  Ramp time of every continuous parameter.
     *
     * The biquad coefficients are not touched here: they are recalculated by
     * the audio callback at a low control rate, so the control thread may
     * call this method while the callback is running.
     */
    void configure(double sample_rate, double smoothing_ms) noexcept;

    /**
     * Change the ramp time of every continuous parameter.
     *
     * Realtime-safe: only the smoothing coefficient is written.
     */
    void set_smoothing_ms(double smoothing_ms) noexcept;

    // ------------------------------------------------------------------
    // Control API  (control thread; realtime-safe)
    // ------------------------------------------------------------------

    /**
     * Set the channel trim of the deck.
     *
     * @param linear_gain  The gain of the whole channel (0.25 … 2.0);
     *                      1.0 is 0 dB.  Values outside the range are
     *                      clamped, values that are not a number are
     *                      ignored.
     *
     * The change is ramped by the audio callback, so it never clicks.
     */
    void set_trim(float linear_gain) noexcept;

    /** Set the linear gain of one equaliser band.  1.0 is unity. */
    void set_eq_gain(int band, float linear_gain) noexcept;

    /** Kill (mute) one equaliser band. */
    void set_eq_kill(int band, bool killed) noexcept;

    /**
     * Set the channel filter.
     *
     * Negative values sweep the low-pass down, positive values sweep the
     * high-pass up, 0 bypasses the filter.
     */
    void set_filter_amount(float amount) noexcept;

    /** Set the resonance (Q) of the filter sections. */
    void set_filter_resonance(double q) noexcept;

    /** Set the channel fader gain. */
    void set_fader_gain(float gain) noexcept;

    // ------------------------------------------------------------------
    // DJ effects  (echo/delay and reverb)
    // ------------------------------------------------------------------

    /**
     * Set the stereo echo of the deck.
     *
     * @param wet       Amount of the echo added to the dry signal (0 … 1).
     * @param feedback  Feedback of the delay line (0 … 0.9).
     * @param delay_ms  Delay time of the echo in milliseconds (20 … 1500).
     */
    void set_fx_echo(float wet, float feedback, float delay_ms) noexcept;

    /**
     * Set the stereo reverb of the deck.
     *
     * @param wet   Amount of the reverb added to the dry signal (0 … 1).
     * @param decay Decay of the room, the feedback of the comb filters
     *              (0 … 0.95).
     */
    void set_fx_reverb(float wet, float decay) noexcept;

    /** Wet mix of the echo. */
    float fx_echo_wet() const noexcept;

    /**
     * Set the stereo flanger of the deck.
     *
     * @param wet       Amount of the flanger added to the dry signal (0 … 1).
     * @param rate_hz   Rate of the LFO in Hz (0.05 … 8.0).
     * @param depth     Depth of the modulation (0 … 1).
     * @param feedback  Feedback of the delay line (0 … 0.9).
     */
    void set_fx_flanger(float wet, float rate_hz, float depth, float feedback) noexcept;

    /**
     * Set the stereo phaser of the deck.
     *
     * @param wet       Amount of the phaser added to the dry signal (0 … 1).
     * @param rate_hz   Rate of the LFO in Hz (0.05 … 8.0).
     * @param depth     Depth of the modulation (0 … 1).
     * @param feedback  Feedback of the cascade (0 … 0.9).
     */
    void set_fx_phaser(float wet, float rate_hz, float depth, float feedback) noexcept;

    /** Wet mix of the reverb. */
    float fx_reverb_wet() const noexcept;

    /** Wet mix of the flanger. */
    float fx_flanger_wet() const noexcept;

    /** Wet mix of the phaser. */
    float fx_phaser_wet() const noexcept;

    // ------------------------------------------------------------------
    // Queries  (control thread)
    // ------------------------------------------------------------------

    /** Current channel trim of the deck (1.0 = 0 dB). */
    float trim() const noexcept;

    /** Effective linear gain of a band (0 while the band is killed). */
    float eq_gain(int band) const noexcept;

    /** True while the band is killed. */
    bool eq_kill(int band) const noexcept;

    /** Current filter amount (-1 … +1). */
    float filter_amount() const noexcept;

    /** Effective cutoff of the active filter section in Hz (0 = bypass). */
    float filter_cutoff() const noexcept;

    /** Current resonance of the filter sections. */
    double filter_resonance() const noexcept;

    /** Current channel fader gain. */
    float fader_gain() const noexcept;

    // ------------------------------------------------------------------
    // Audio callback API
    // ------------------------------------------------------------------

    /**
     * Process `frames` interleaved stereo frames in place.
     *
     * @param interleaved   The frames to process; they are replaced by the
     *                      processed signal.
     * @param frames        Number of stereo frames.
     * @param pre_fader_out Optional buffer that receives the post-trim,
     *                      post-equaliser, post-filter but PRE-FADER stereo
     *                      samples.  It must hold at least `frames * 2`
     *                      values.  When it is null the tap is skipped.  The
     *                      cue bus uses it to monitor a deck whose channel
     *                      fader is closed (AUDIO-009).
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void process(float* interleaved, uint32_t frames, float* pre_fader_out = nullptr) noexcept;

    /** Peak level of the left channel since the last reset. */
    float peak_left() const noexcept;

    /** Peak level of the right channel since the last reset. */
    float peak_right() const noexcept;

    /** Clear both meters. */
    void reset_meters() noexcept;

private:
    /** Update the biquad coefficients from the smoothed parameters. */
    void update_coefficients() noexcept;

    /** Cutoff of the low-pass section for a sweep position of 0 … 1. */
    static double lowpass_cutoff(double sweep) noexcept;

    /** Cutoff of the high-pass section for a sweep position of 0 … 1. */
    static double highpass_cutoff(double sweep) noexcept;

    // --- targets, written by the control thread ------------------------
    std::atomic<float>  trim_target_;
    std::atomic<float>  eq_gain_[EQ_BAND_COUNT];
    std::atomic<bool>   eq_kill_[EQ_BAND_COUNT];
    std::atomic<float>  filter_amount_;
    std::atomic<double> filter_q_;
    std::atomic<float>  fader_gain_;

    // --- realtime state, only touched by the audio callback ------------
    // The sample rate and the smoothing coefficient are written by the
    // control thread and read by the audio callback, so they are atomic.
    std::atomic<double> sample_rate_{44100.0};
    std::atomic<float>  smoothing_coef_{0.002f};
    float  smoothed_trim_{defaults::TRIM_DEFAULT};
    float  smoothed_eq_[EQ_BAND_COUNT]{1.0f, 1.0f, 1.0f};
    float  smoothed_filter_{0.0f};
    float  smoothed_fader_{1.0f};

    // Every section keeps one filter state per channel.  A shared state
    // would couple the channels: the right channel would be filtered with the
    // state the left channel left behind, which changes the measured gain of
    // the equaliser and the attenuation of the channel filter.
    Biquad eq_biquads_[EQ_BAND_COUNT][2];
    Biquad lowpass_biquad_[2];
    Biquad highpass_biquad_[2];

    // DJ effects (stereo echo and stereo reverb) of the deck.
    DeckFx fx_;

    uint32_t coeff_counter_{1};
    int      active_filter_{-1};  ///< -1 = bypass, 0 = low-pass, 1 = high-pass.

    PeakMeter meter_left_;
    PeakMeter meter_right_;
    std::atomic<float> peak_left_{0.0f};
    std::atomic<float> peak_right_{0.0f};
};

} // namespace phairdj
