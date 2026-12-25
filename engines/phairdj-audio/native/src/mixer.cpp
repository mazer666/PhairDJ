// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * mixer.cpp — Master mixer implementation.
 */

#include "mixer.hpp"

#include "deck_chain.hpp"
#include "engine_internal.hpp"
#include "recorder.hpp"

#include <algorithm>
#include <cmath>
#include <chrono>
#include <cstring>
#include <thread>

namespace phairdj {

namespace {

/** The owner of the engine: nobody renders. */
constexpr int kRenderOwnerFree = 0;
/** The realtime callback of the audio device renders. */
constexpr int kRenderOwnerRealtime = 1;
/** An offline render of the control thread renders. */
constexpr int kRenderOwnerOffline = 2;

} // namespace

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
    limiter_.configure(rate);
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
// Cue bus  (AUDIO-009)
// ---------------------------------------------------------------------------

void Mixer::set_deck_cue(int deck, bool enabled) noexcept {
    if (deck < 0 || deck >= MAX_DECKS) return;
    deck_cue_[deck].store(enabled, std::memory_order_relaxed);
}

bool Mixer::is_deck_cue(int deck) const noexcept {
    if (deck < 0 || deck >= MAX_DECKS) return false;
    return deck_cue_[deck].load(std::memory_order_relaxed);
}

void Mixer::set_cue_mix(float v) noexcept {
    cue_mix_.store(std::clamp(v, defaults::CUE_MIX_MIN, defaults::CUE_MIX_MAX),
                   std::memory_order_relaxed);
}

void Mixer::set_cue_gain(float v) noexcept {
    cue_gain_.store(std::clamp(v, defaults::CUE_GAIN_MIN, defaults::CUE_GAIN_MAX),
                    std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// process_block  (realtime-safe)
// ---------------------------------------------------------------------------

void Mixer::process_block(float* out, uint32_t frames) noexcept {
    // The realtime callback never waits.  When an offline render owns the
    // engine, the block stays silent: the offline render and the device
    // output must not share the state of the mixer and of the decks.
    if (offline_render_pending_.load(std::memory_order_acquire)) {
        std::memset(out, 0, static_cast<std::size_t>(frames) * 2 * sizeof(float));
        return;
    }

    int expected = kRenderOwnerFree;
    if (!render_owner_.compare_exchange_strong(expected, kRenderOwnerRealtime,
                                              std::memory_order_acquire,
                                              std::memory_order_relaxed)) {
        // The offline render owns the engine.  Silence, no wait.
        std::memset(out, 0, static_cast<std::size_t>(frames) * 2 * sizeof(float));
        return;
    }

    render_block(out, frames);

    // The recorder captures the master output behind the limiter — the
    // signal that really leaves the mixer.  The capture only copies into a
    // pre-allocated ring buffer, so the callback stays realtime-safe.
    //
    // The capture sits in the master path on purpose: the offline cue
    // render (process_cue_block) must not add a second copy of the master
    // signal to the recording.
    if (recorder_ != nullptr) {
        recorder_->push(out, frames);
    }

    render_owner_.store(kRenderOwnerFree, std::memory_order_release);
}

void Mixer::process_cue_block(float* out, uint32_t frames) noexcept {
    // The cue blend needs the master signal, so the master is rendered
    // first and then replaced by the cue bus.
    render_block(out, frames);
    const uint32_t copied = std::min(frames, SCRATCH);
    std::memcpy(out, cue_out_buf_,
                static_cast<std::size_t>(copied) * 2 * sizeof(float));
    // The frames beyond the scratch size carry no cue signal — they stay
    // silent, exactly like the master output does.
    if (copied < frames) {
        std::memset(out + static_cast<std::ptrdiff_t>(copied) * 2, 0,
                    static_cast<std::size_t>(frames - copied) * 2 * sizeof(float));
    }
}

// ---------------------------------------------------------------------------
// Offline render  (control thread)
// ---------------------------------------------------------------------------

void Mixer::acquire_offline_render() noexcept {
    // The pending flag makes the realtime callback leave the engine alone
    // from now on; the wait below covers the callback that is already
    // running.  The wait is short: a realtime callback renders one block.
    offline_render_pending_.store(true, std::memory_order_release);
    for (;;) {
        int expected = kRenderOwnerFree;
        if (render_owner_.compare_exchange_strong(expected, kRenderOwnerOffline,
                                                  std::memory_order_acquire,
                                                  std::memory_order_relaxed)) {
            return;
        }
        std::this_thread::sleep_for(std::chrono::microseconds(100));
    }
}

void Mixer::release_offline_render() noexcept {
    render_owner_.store(kRenderOwnerFree, std::memory_order_release);
    offline_render_pending_.store(false, std::memory_order_release);
}

void Mixer::process_block_offline(float* out, uint32_t frames) noexcept {
    acquire_offline_render();
    render_block(out, frames);
    if (recorder_ != nullptr) {
        recorder_->push(out, frames);
    }
    release_offline_render();
}

void Mixer::process_cue_block_offline(float* out, uint32_t frames) noexcept {
    acquire_offline_render();
    process_cue_block(out, frames);
    release_offline_render();
}

void Mixer::render_block(float* master_out, uint32_t frames) noexcept {
    // A null output buffer is a programming error; the C ABI refuses it
    // before the call, the guard keeps the callback from writing to it.
    if (master_out == nullptr || frames == 0) return;

    // Zero the output buffer first.
    std::memset(master_out, 0, static_cast<std::size_t>(frames) * 2 * sizeof(float));

    const float xf = crossfader_.load(std::memory_order_relaxed);
    float target_a = 0.0f;
    float target_b = 0.0f;
    xfade_gains(xf, target_a, target_b);
    const float target_master = master_gain_.load(std::memory_order_relaxed);
    const bool muted = panic_mute_.load(std::memory_order_relaxed);
    const float coef = smoothing_coef_.load(std::memory_order_relaxed);

    const uint32_t safe_frames = std::min(frames, SCRATCH);

    // The cue bus starts with silence.
    std::memset(cue_scratch_, 0, static_cast<std::size_t>(safe_frames) * 2 * sizeof(float));

    // Let the decks fill their scratch buffers.  A cued deck also delivers
    // its pre-fader signal, which feeds the cue bus.
    for (int d = 0; d < MAX_DECKS; ++d) {
        if (!decks_[d]) continue;
        std::memset(deck_buf_[d], 0,
                    static_cast<std::size_t>(safe_frames) * 2 * sizeof(float));
        const bool cued = deck_cue_[d].load(std::memory_order_relaxed);
        decks_[d]->mix_into(deck_buf_[d], safe_frames, cued ? cue_deck_buf_ : nullptr);
        if (cued) {
            for (uint32_t i = 0; i < safe_frames * 2; ++i) {
                cue_scratch_[i] += cue_deck_buf_[i];
            }
        }
    }

    // The performance sampler is rendered into its own buffer.  It joins
    // the master bus before the peak limiter, so a sampler hit never clips
    // the master output.
    const bool has_sampler = sampler_ != nullptr;
    if (has_sampler) {
        std::memset(sampler_buf_, 0,
                    static_cast<std::size_t>(safe_frames) * 2 * sizeof(float));
        sampler_->mix_into(sampler_buf_, safe_frames);
    }

    // The library preview is rendered into its own buffer as well.  It joins
    // the cue bus below and nothing else: the house output never carries the
    // audition of a library track.
    const bool has_preview = preview_ != nullptr;
    if (has_preview) {
        std::memset(preview_buf_, 0,
                    static_cast<std::size_t>(safe_frames) * 2 * sizeof(float));
        preview_->mix_into(preview_buf_, safe_frames);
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

        const uint32_t idx = i * 2;

        for (int d = 0; d < MAX_DECKS; ++d) {
            if (!decks_[d]) continue;
            const float deck_gain = (d == 0) ? gain_a : gain_b;
            master_out[idx]     += deck_buf_[d][idx]     * deck_gain * gain_master;
            master_out[idx + 1] += deck_buf_[d][idx + 1] * deck_gain * gain_master;
        }

        if (has_sampler) {
            // The sampler follows the master gain, but not the crossfader:
            // a pad is an instrument on the master bus, not a deck.
            master_out[idx]     += sampler_buf_[idx]     * gain_master;
            master_out[idx + 1] += sampler_buf_[idx + 1] * gain_master;
        }
    }

    smoothed_cross_a_ = gain_a;
    smoothed_cross_b_ = gain_b;
    smoothed_master_ = gain_master;

    // Smooth peak limiter at -0.3 dBFS — the last stage before the mute.
    limiter_.process(master_out, frames);

    // The master meter reads the signal after the panic mute.
    for (uint32_t i = 0; i < frames; ++i) {
        meter_left_.process(master_out[i * 2]);
        meter_right_.process(master_out[i * 2 + 1]);
    }
    peak_left_.store(meter_left_.value(), std::memory_order_relaxed);
    peak_right_.store(meter_right_.value(), std::memory_order_relaxed);

    // The cue bus blends the cue signal with the master signal and scales
    // the result with the cue gain.  Both parameters are ramped per sample,
    // so a change of the cue source never clicks.
    //
    // The library preview joins the cue bus: it is an audition in the
    // headphones and never reaches the house output.  It is added after the
    // blend, so the blend of the cue bus does not dim the audition; the cue
    // gain scales it like the rest of the cue bus.
    //
    // With the split cue engaged (Wave 19A) there is no blend: the cue bus
    // plays on the left channel and the master bus on the right channel.
    const float target_cue_mix = cue_mix_.load(std::memory_order_relaxed);
    const float target_cue_gain = cue_gain_.load(std::memory_order_relaxed);
    const bool split = cue_split_enabled_.load(std::memory_order_relaxed);
    float cue_mix = smoothed_cue_mix_;
    float cue_gain = smoothed_cue_gain_;

    for (uint32_t i = 0; i < frames; ++i) {
        cue_mix  = smooth_step(cue_mix, target_cue_mix, coef);
        cue_gain = smooth_step(cue_gain, target_cue_gain, coef);

        if (i >= safe_frames) continue;

        const uint32_t idx = i * 2;
        const float preview_left  = has_preview ? preview_buf_[idx] : 0.0f;
        const float preview_right = has_preview ? preview_buf_[idx + 1] : 0.0f;

        if (split) {
            // Split cue: the left channel carries the cue bus (the cued
            // decks and the library preview), the right channel the master
            // bus.  Both are folded to mono, so a difference between the
            // channels of a source does not leak into the other ear.  The
            // cue gain scales both sides, so the switch of the mode does not
            // change the loudness of the headphones.
            const float cue_mono = 0.5f * (cue_scratch_[idx] + preview_left +
                                            cue_scratch_[idx + 1] + preview_right);
            const float master_mono = 0.5f * (master_out[idx] + master_out[idx + 1]);
            cue_out_buf_[idx]     = cue_mono * cue_gain;
            cue_out_buf_[idx + 1] = master_mono * cue_gain;
            continue;
        }

        const float mix_master = cue_mix;
        const float mix_cue = 1.0f - cue_mix;
        cue_out_buf_[idx] =
            (mix_cue * cue_scratch_[idx] + mix_master * master_out[idx] + preview_left) *
            cue_gain;
        cue_out_buf_[idx + 1] =
            (mix_cue * cue_scratch_[idx + 1] + mix_master * master_out[idx + 1] +
             preview_right) *
            cue_gain;
    }

    smoothed_cue_mix_ = cue_mix;
    smoothed_cue_gain_ = cue_gain;
}

// ---------------------------------------------------------------------------
// Cue ring buffer  (AUDIO-009, second output stream)
// ---------------------------------------------------------------------------

void Mixer::push_cue_block(uint32_t frames) noexcept {
    // The cue bus of the last render holds at most SCRATCH frames; the rest
    // of the buffer is stale and must not be handed on.
    const uint32_t safe_frames = std::min(frames, SCRATCH);
    if (safe_frames == 0) return;

    // A full ring buffer drops the new frames: the master callback must
    // never block on the cue stream.
    cue_ring_.push(cue_out_buf_, static_cast<std::size_t>(safe_frames) * 2);
}

std::size_t Mixer::pop_cue_block(float* out, uint32_t frames) noexcept {
    if (!out || frames == 0) return 0;

    const std::size_t wanted = static_cast<std::size_t>(frames) * 2;
    const std::size_t got = cue_ring_.pop(out, wanted);

    // The frames the ring buffer does not hold stay silent.  The samples
    // the pop wrote are complete, so only the tail needs to be cleared.
    if (got < wanted) {
        std::memset(out + got, 0, (wanted - got) * sizeof(float));
    }
    return got;
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

namespace {

/** Half of π: the quarter turn of the equal-power crossfader curve. */
constexpr float HALF_PI = 1.5707963267948966f;

/**
 * Gain of Deck A of the ScratchCut curve.
 *
 * The deck stays at unity until the outer cut region begins and is then cut
 * to silence with a smoothstep curve, so the gain changes without a jump in
 * its slope.
 */
float scratch_cut_gain_a(float t) noexcept {
    const float edge = 1.0f - defaults::CROSSFADER_SCRATCH_CUT_WIDTH;
    if (t <= edge) return 1.0f;
    return 1.0f - smoothstep01((t - edge) / defaults::CROSSFADER_SCRATCH_CUT_WIDTH);
}

/**
 * Gain of Deck B of the ScratchCut curve.
 *
 * The mirror image of `scratch_cut_gain_a()`: the deck stays at unity until
 * the outer cut region begins and is then cut to silence.
 */
float scratch_cut_gain_b(float t) noexcept {
    const float edge = defaults::CROSSFADER_SCRATCH_CUT_WIDTH;
    if (t >= edge) return 1.0f;
    return smoothstep01(t / defaults::CROSSFADER_SCRATCH_CUT_WIDTH);
}

} // namespace

void Mixer::xfade_gains(float pos, float& gain_a, float& gain_b) const noexcept {
    // The position is normalised: 0.0 = Deck A, 1.0 = Deck B.
    const float t = std::clamp(pos, 0.0f, 1.0f);

    switch (crossfader_curve_.load(std::memory_order_relaxed)) {
        case PhairdjCrossfaderCurve_Linear:
            // Straight blend: deck A = 1 - t, deck B = t.
            gain_a = 1.0f - t;
            gain_b = t;
            return;

        case PhairdjCrossfaderCurve_ScratchCut:
            // Both decks stay at unity in the middle of the travel; the cut
            // happens in the outer region of the crossfader.
            gain_a = scratch_cut_gain_a(t);
            gain_b = scratch_cut_gain_b(t);
            return;

        case PhairdjCrossfaderCurve_ConstantPower:
        default:
            // Equal-power law: deck A = cos(t * π/2), deck B = sin(t * π/2).
            // Evaluated at 0 → A=1,B=0; at 0.5 → A≈0.707,B≈0.707; at 1 → A=0,B=1.
            gain_a = std::cos(t * HALF_PI);
            gain_b = std::sin(t * HALF_PI);
            return;
    }
}


} // namespace phairdj

// ---------------------------------------------------------------------------
// C ABI: mixer state read-back
// ---------------------------------------------------------------------------
//
// The read-back of the mixer state belongs to the master mixer, therefore it
// lives in this file.  The functions stand outside `namespace phairdj`,
// because the C ABI has no namespaces.
//
// Every value is read from an atomic of the deck chain: the functions take no
// lock, allocate nothing and call no system, so they are safe to call from
// the control thread while the audio callback renders.

extern "C" {

PhairdjResult phairdj_engine_get_deck_mixer_state(PhairdjEngine*         engine,
                                                  uint32_t               deck_index,
                                                  PhairdjDeckMixerState* out_state) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!out_state) return PhairdjResult_InvalidArg;
    if (!engine->decks[deck_index]) return PhairdjResult_InvalidArg;

    const phairdj::DeckChain& chain = engine->decks[deck_index]->chain();

    out_state->eq_low  = chain.eq_gain(phairdj::EQ_BAND_LOW);
    out_state->eq_mid  = chain.eq_gain(phairdj::EQ_BAND_MID);
    out_state->eq_high = chain.eq_gain(phairdj::EQ_BAND_HIGH);
    out_state->trim    = chain.trim();
    out_state->fader   = chain.fader_gain();

    out_state->filter            = chain.filter_amount();
    out_state->filter_resonance  = static_cast<float>(chain.filter_resonance());
    out_state->filter_cutoff_hz  = chain.filter_cutoff();

    out_state->fx_echo_wet    = chain.fx_echo_wet();
    out_state->fx_reverb_wet  = chain.fx_reverb_wet();
    out_state->fx_flanger_wet = chain.fx_flanger_wet();
    out_state->fx_phaser_wet  = chain.fx_phaser_wet();
    // A single number for the effect section: the larger of the wet mixes.
    out_state->fx_mix = std::max(std::max(chain.fx_echo_wet(), chain.fx_reverb_wet()),
                                 std::max(chain.fx_flanger_wet(), chain.fx_phaser_wet()));

    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_get_crossfader(PhairdjEngine* engine, float* out_position) {
    if (!engine) return PhairdjResult_InvalidArg;
    if (!out_position) return PhairdjResult_InvalidArg;
    if (!engine->mixer) return PhairdjResult_InvalidArg;

    // The mixer holds the clamped position, so the report is the position the
    // mixer really uses.
    *out_position = engine->mixer->crossfader_position();
    return PhairdjResult_Ok;
}

} // extern "C"
