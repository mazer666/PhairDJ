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

#include "../include/phairdj_engine.h"
#include "deck.hpp"
#include "dsp.hpp"
#include "engine_defaults.hpp"
#include "limiter.hpp"
#include "preview.hpp"
#include "ringbuffer.hpp"
#include "sampler.hpp"

#include <algorithm>
#include <array>
#include <atomic>
#include <cstddef>
#include <cstdint>

namespace phairdj {

constexpr int MAX_DECKS = 2;

/** The master mix recorder (may be null — no recorder attached). */
class Recorder;

/** Frames the cue ring buffer holds between the master and the cue stream. */
constexpr std::size_t CUE_RING_FRAMES = 8192;

/** Interleaved stereo samples of the cue ring buffer (two per frame). */
constexpr std::size_t CUE_RING_SAMPLES = CUE_RING_FRAMES * 2;

/**
 * The ring buffer that carries the cue bus from the master callback to the
 * cue callback.
 *
 * It is a single-producer / single-consumer buffer: the master callback
 * pushes, the cue callback pops.  The memory is allocated once, when the
 * mixer is constructed — the audio callbacks never allocate.
 */
using CueRingBuffer = RingBuffer<float, CUE_RING_SAMPLES>;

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
     *
     * The shape of the blend depends on the crossfader curve, see
     * `set_crossfader_curve()`.
     */
    void set_crossfader(float v) noexcept {
        crossfader_.store(std::clamp(v, 0.0f, 1.0f));
    }

    /**
     * The effective position of the crossfader (0.0 = Deck A, 1.0 = Deck B).
     *
     * The value is clamped to the travel of the crossfader, so it is the
     * position the mixer really uses.
     */
    float crossfader_position() const noexcept {
        return crossfader_.load(std::memory_order_relaxed);
    }

    /**
     * Select the curve the crossfader follows (MIXER-003).
     *
     * The curve is read once per block; a change is ramped like every other
     * continuous parameter, so it never clicks.
     */
    void set_crossfader_curve(PhairdjCrossfaderCurve curve) noexcept {
        crossfader_curve_.store(curve, std::memory_order_relaxed);
    }

    /** The curve the crossfader follows. */
    PhairdjCrossfaderCurve crossfader_curve() const noexcept {
        return crossfader_curve_.load(std::memory_order_relaxed);
    }

    /**
     * Attach the performance sampler to the mixer.
     *
     * The pads of the sampler are mixed into the master bus before the peak
     * limiter.  The mixer does not own the sampler; the engine does.
     */
    void set_sampler(Sampler* sampler) noexcept { sampler_ = sampler; }

    /**
     * Attach the library preview player to the mixer.
     *
     * The preview is mixed into the cue bus and into nothing else: the house
     * output never carries the audition of a library track, and neither deck
     * is disturbed by it.  The mixer does not own the player; the engine does.
     */
    void set_preview(PreviewPlayer* preview) noexcept { preview_ = preview; }

    /**
     * Attach the master mix recorder to the mixer.
     *
     * The recorder captures the master output behind the peak limiter — the
     * signal that really leaves the mixer.  The mixer does not own the
     * recorder; the engine does.
     */
    void set_recorder(Recorder* recorder) noexcept { recorder_ = recorder; }

    /** Engage or release the panic mute (MIXER-007). */
    void set_panic_mute(bool muted) noexcept {
        panic_mute_.store(muted, std::memory_order_relaxed);
    }

    /** True while the panic mute is engaged. */
    bool is_panic_muted() const noexcept {
        return panic_mute_.load(std::memory_order_relaxed);
    }

    // ------------------------------------------------------------------
    // Cue bus  (AUDIO-009)
    // ------------------------------------------------------------------
    //
    // The cue bus is a second monitor mix.  It carries the audio of the
    // decks whose cue source is selected, taken BEFORE the channel fader, so
    // a deck can be cued while its fader is closed.  The cue blend mixes the
    // cue signal with the master signal and the cue gain scales the result.
    //
    // The split cue (Wave 19A) replaces the blend: the cue signal plays on
    // the left channel and the master signal on the right channel.

    /**
     * Select or deselect the cue source of a deck.
     *
     * @param deck    Deck index (0 = Deck A, 1 = Deck B).
     * @param enabled True when the deck feeds the cue bus.
     */
    void set_deck_cue(int deck, bool enabled) noexcept;

    /** True when the deck feeds the cue bus. */
    bool is_deck_cue(int deck) const noexcept;

    /**
     * Blend of the cue bus (0.0 = cue signal only, 1.0 = master only).
     * The value is clamped to the range the blend accepts.
     */
    void set_cue_mix(float v) noexcept;

    /**
     * Gain of the cue bus (0.0 = muted, 1.0 = unity).
     * The value is clamped to the range the gain accepts.
     */
    void set_cue_gain(float v) noexcept;

    /**
     * Engage or release the split cue (Wave 19A).
     *
     * Released (the default): the cue bus is the normal blend of the cue
     * signal and the master signal and plays on both channels.
     *
     * Engaged: the left channel carries the cue bus (the cued decks and the
     * library preview) and the right channel carries the master bus.  Both
     * are folded to mono and scaled with the cue gain.  The blend of the cue
     * bus is not used in this mode — the two signals are separated, not
     * mixed.
     *
     * The flag is read from an atomic inside the audio callback, so the
     * switch costs no allocation and no lock.
     */
    void set_cue_split(bool enabled) noexcept {
        cue_split_enabled_.store(enabled, std::memory_order_relaxed);
    }

    /** True while the split cue is engaged. */
    bool is_cue_split() const noexcept {
        return cue_split_enabled_.load(std::memory_order_relaxed);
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
     * The cue bus is rendered along with the master signal; the result is
     * available through `cue_block()`.
     *
     * When a recorder is attached, the master output behind the limiter is
     * captured.  The capture happens here and not in the render, so that
     * the offline cue render does not add a second copy of the master
     * signal to a recording.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void process_block(float* out, uint32_t frames) noexcept;

    /**
     * Render `frames` frames and write the cue bus into `out`.
     *
     * The master signal is rendered internally as well — the cue blend needs
     * it — and the cue bus replaces it in `out`.  The render consumes the
     * deck buffers, exactly like `process_block()` does.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void process_cue_block(float* out, uint32_t frames) noexcept;

    // ------------------------------------------------------------------
    // Offline render  (control thread)
    // ------------------------------------------------------------------
    //
    // The offline render and the realtime callback must never run at the
    // same time: they share the state of the mixer (the ramps of the
    // crossfader and of the master gain, the limiter) and the state of the
    // decks (the scratch buffers and the ring buffers).  A render that
    // interleaves with the device output therefore corrupts both.
    //
    // The offline render takes the ownership of the engine and holds it for
    // the whole render; the realtime callback notices the pending offline
    // render and leaves the engine alone.  The realtime callback never
    // waits: it renders silence for the block it cannot own.

    /**
     * Render `frames` frames from the control thread.
     *
     * Behaves like `process_block()`, but takes the ownership of the engine
     * first, so that no realtime callback renders at the same time.
     *
     * Not realtime-safe: it waits for the running realtime callback to
     * finish.  Control thread only.
     */
    void process_block_offline(float* out, uint32_t frames) noexcept;

    /**
     * Render the cue bus from the control thread.
     *
     * Behaves like `process_cue_block()`, but takes the ownership of the
     * engine first.  Control thread only.
     */
    void process_cue_block_offline(float* out, uint32_t frames) noexcept;

    /** The cue bus of the last render (interleaved stereo). */
    const float* cue_block() const noexcept { return cue_out_buf_; }

    // ------------------------------------------------------------------
    // Cue ring buffer  (AUDIO-009, second output stream)
    // ------------------------------------------------------------------
    //
    // The ring buffer hands the cue bus from the master callback to the
    // callback of the cue stream.  It is lock-free on both sides and holds
    // its memory from the construction of the mixer on.

    /**
     * Push the cue bus of the last render into the ring buffer.
     *
     * Producer side: only the master callback may call this.  When the ring
     * buffer is full the frames are dropped instead of blocking the master
     * callback — a late cue stream is better than a stalled master output.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void push_cue_block(uint32_t frames) noexcept;

    /**
     * Pop `frames` interleaved stereo frames from the ring buffer into `out`.
     *
     * Consumer side: only the cue callback may call this.  The frames the
     * ring buffer does not hold stay silent, so an underrun is inaudible
     * instead of repeating stale audio.
     *
     * @return The number of samples (two per frame) written to `out`.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    std::size_t pop_cue_block(float* out, uint32_t frames) noexcept;

    /** Number of cue frames the ring buffer holds right now. */
    std::size_t cue_ring_frames() const noexcept {
        return cue_ring_.read_available() / 2;
    }

    // ------------------------------------------------------------------
    // Meters
    // ------------------------------------------------------------------

    /** Peak level of the master output (after limiter and panic mute). */
    float master_peak_left()  const noexcept { return peak_left_.load(std::memory_order_relaxed);  }
    float master_peak_right() const noexcept { return peak_right_.load(std::memory_order_relaxed); }

private:
    /**
     * Gains of both decks for a crossfader position and the current curve.
     *
     * The position is 0.0 (Deck A) … 1.0 (Deck B); the curve shapes the two
     * gains.  Constant power uses cos/sin, the linear curve blends straight,
     * the ScratchCut curve keeps a deck at unity until the outer cut region.
     */
    void xfade_gains(float pos, float& gain_a, float& gain_b) const noexcept;

    /**
     * Render the master signal into `master_out` and the cue bus into the
     * internal cue buffer.
     *
     * Every buffer lives in the object, so the callback never allocates.
     */
    void render_block(float* master_out, uint32_t frames) noexcept;

    /**
     * Take the ownership of the engine for an offline render.
     *
     * Waits until the running realtime callback has left the engine and
     * blocks the realtime callbacks that follow.  Control thread only.
     */
    void acquire_offline_render() noexcept;

    /** Give the ownership of the engine back. */
    void release_offline_render() noexcept;

    /** True while an offline render owns the engine. */
    std::atomic<bool>            offline_render_pending_{false};

    /** The owner of the engine: 0 = free, 1 = realtime, 2 = offline. */
    std::atomic<int>             render_owner_{0};

    std::array<Deck*, MAX_DECKS> decks_;

    /** The performance sampler (may be null — no sampler attached). */
    Sampler*                     sampler_{nullptr};
    /** The library preview player (may be null — no preview attached). */
    PreviewPlayer*               preview_{nullptr};
    /** The master mix recorder (may be null — no recorder attached). */
    Recorder*                    recorder_{nullptr};
    std::atomic<float>           crossfader_{0.5f};
    std::atomic<PhairdjCrossfaderCurve>
                                 crossfader_curve_{PhairdjCrossfaderCurve_ConstantPower};
    std::atomic<float>           master_gain_{1.0f};
    std::atomic<bool>            panic_mute_{false};

    // Cue bus (AUDIO-009) — targets are written by the control thread.
    std::atomic<bool>            deck_cue_[MAX_DECKS]{false, false};
    std::atomic<float>           cue_mix_{defaults::CUE_MIX_DEFAULT};
    std::atomic<float>           cue_gain_{defaults::CUE_GAIN_DEFAULT};

    // The split cue (Wave 19A) — the flag is written by the control thread
    // and read once per block by the audio callback.
    std::atomic<bool>            cue_split_enabled_{defaults::CUE_SPLIT_DEFAULT};

    // Ramp state — only touched by the audio callback.
    std::atomic<double>          sample_rate_{44100.0};
    std::atomic<float>           smoothing_coef_{0.002f};
    float                        smoothed_cross_a_{0.70710678f};
    float                        smoothed_cross_b_{0.70710678f};
    float                        smoothed_master_{1.0f};
    float                        smoothed_cue_mix_{defaults::CUE_MIX_DEFAULT};
    float                        smoothed_cue_gain_{defaults::CUE_GAIN_DEFAULT};

    // Master meter — the reading is taken after the panic mute.
    PeakMeter                    meter_left_;
    PeakMeter                    meter_right_;
    std::atomic<float>           peak_left_{0.0f};
    std::atomic<float>           peak_right_{0.0f};

    // Smooth peak limiter (MIXER-005) — the last stage before the mute.
    PeakLimiter                  limiter_;

    // Per-deck scratch buffers (no alloc in callback).
    static constexpr uint32_t SCRATCH = defaults::MAX_BLOCK_FRAMES;

    // The mixer asks a deck for at most SCRATCH frames and writes them into
    // a scratch buffer of that size.  The deck must never mix more frames
    // than the mixer asks for, otherwise the buffer would overflow.
    static_assert(Deck::SCRATCH_FRAMES >= SCRATCH,
                  "the mixer must not ask a deck for more frames than it can mix");

    float deck_buf_[MAX_DECKS][SCRATCH * 2]{};

    // The signal of the performance sampler (no alloc in callback).
    float sampler_buf_[SCRATCH * 2]{};

    // The signal of the library preview (no alloc in callback).  It reaches
    // the cue bus only.
    float preview_buf_[SCRATCH * 2]{};

    // Cue bus buffers (no alloc in callback).
    //   cue_scratch_  — sum of the pre-fader signals of the cued decks.
    //   cue_deck_buf_ — pre-fader signal of the deck that is mixed in.
    //   cue_out_buf_  — the rendered cue bus.
    float cue_scratch_[SCRATCH * 2]{};
    float cue_deck_buf_[SCRATCH * 2]{};
    float cue_out_buf_[SCRATCH * 2]{};

    // The cue bus handed to the second output stream.  Its memory belongs
    // to the mixer and exists from the construction on, so the audio
    // callbacks never allocate.
    CueRingBuffer                cue_ring_;
};

} // namespace phairdj
