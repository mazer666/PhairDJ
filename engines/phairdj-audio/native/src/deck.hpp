// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck.hpp — One playback deck.
 *
 * A Deck owns a Decoder, a RingBuffer and a DeckChain.  A background thread
 * keeps the RingBuffer filled.  The realtime audio callback reads from the
 * buffer without any locking and runs the DeckChain (equaliser, filter,
 * channel fader) on the audio it produces.
 *
 * Thread model:
 *   - Loader thread: calls load(), prefill().
 *   - Prefetch thread: calls fill_buffer() continuously.
 *   - Audio callback (RT): calls read_frames(), set_*() setters.
 *   - Control thread (Rust/UI): calls play(), pause(), seek(), set_*().
 *
 * Setters that are realtime-safe use atomics.  Non-RT operations (load,
 * seek) signal the prefetch thread and do work there.
 */

#pragma once

#include "deck_chain.hpp"
#include "deck_platter.hpp"
#include "decoder.hpp"
#include "engine_defaults.hpp"
#include "ringbuffer.hpp"
#include "time_stretch.hpp"

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <memory>
#include <mutex>
#include <string>
#include <thread>

namespace phairdj {

// Ring buffer large enough for ~2 seconds of stereo float at 48 kHz.
// 2 * 48000 * 2 = 192 000 ≈ 262 144 = 2^18
constexpr std::size_t DECK_RING_CAP = 1 << 18;  // 262 144 floats (~1 MB)

/**
 * Playback state of a deck — read by the audio callback atomically.
 */
struct DeckPlayState {
    std::atomic<bool>     playing{false};
    std::atomic<float>    pitch{1.0f};   ///< Playback rate (1.0 = normal).
    std::atomic<bool>     key_lock{false};  ///< Master tempo (pitch preserved).

    // Stem gains: [0]=vocals [1]=drums [2]=bass [3]=other.
    std::atomic<float>    stem_gain[4];

    DeckPlayState() {
        for (auto& g : stem_gain) g.store(1.0f);
    }
};

/**
 * One playback deck.
 */
class Deck {
public:
    /**
     * Largest number of frames the deck mixes in one call.
     *
     * The mixer asks a deck for at most this many frames; the deck never
     * mixes more, whatever the caller asks for.
     */
    static constexpr uint32_t SCRATCH_FRAMES = 4096;

    Deck();
    ~Deck();

    // Non-copyable.
    Deck(const Deck&) = delete;
    Deck& operator=(const Deck&) = delete;

    // ------------------------------------------------------------------
    // Control API  (called from the Rust/UI thread)
    // ------------------------------------------------------------------

    /** Load a file.  Stops any current playback and starts prefetching. */
    bool load(const std::string& path, uint32_t sample_rate);

    /** Load 4 stems. */
    bool load_stems(const std::string& path_main,
                    const std::string& path_v,
                    const std::string& path_d,
                    const std::string& path_b,
                    const std::string& path_o,
                    uint32_t sample_rate);

    /** Start playback. */
    void play();

    /** Pause playback.  Position is retained. */
    void pause();

    /**
     * Seek to `frame` (in output sample-rate frames).
     * Issues a seek on the decoder and re-fills the ring buffer.
     */
    void seek(uint64_t frame);

    /** Return the playback position in output frames. */
    uint64_t position() const;

    /**
     * Wake the prefetch thread so that it refills the ring buffer.
     *
     * The offline render calls this before it renders, so that the producer
     * refills the buffer while the render consumes it.  Without the wakeup
     * the producer sleeps up to 20 ms and the render drains the buffer.
     *
     * Control thread only: the function takes a mutex and signals a
     * condition variable, so it must never be called from the realtime
     * audio callback.
     */
    void wake_prefetch();

    /** Return metadata if a file is loaded; nullptr otherwise. */
    const AudioInfo* audio_info() const;

    // ------------------------------------------------------------------
    // Cue points  (DECK-003)
    // ------------------------------------------------------------------

    /** Store a cue point in `slot`.  Returns false for an invalid slot. */
    bool set_cue(int slot, uint64_t frame) noexcept;

    /** Remove the cue point of `slot`.  Returns false for an invalid slot. */
    bool clear_cue(int slot) noexcept;

    /** True when `slot` holds a cue point. */
    bool has_cue(int slot) const noexcept;

    /** The frame stored in `slot` (0 when the slot is empty). */
    uint64_t cue_frame(int slot) const noexcept;

    /**
     * Jump to the cue point of `slot`.
     * Returns false for an invalid slot or an empty slot.
     */
    bool jump_to_cue(int slot);

    // ------------------------------------------------------------------
    // Loop region  (DECK-004)
    // ------------------------------------------------------------------

    /**
     * Set the loop region of the deck.
     *
     * A region whose end is not after its start is refused (returns false).
     * Enabling a loop anchors the deck at the in-point, so the region is
     * entered from its beginning.
     */
    bool set_loop(uint64_t start_frame, uint64_t end_frame, bool enabled);

    /** Remove the loop region of the deck. */
    void clear_loop();

    bool     loop_enabled() const noexcept;
    uint64_t loop_start()   const noexcept;
    uint64_t loop_end()     const noexcept;

    // ------------------------------------------------------------------
    // Slip mode  (slip loop and beat-roll)
    // ------------------------------------------------------------------

    /**
     * Engage or release the slip mode of the deck.
     *
     * While the slip mode is engaged the deck keeps a hidden playhead: it
     * advances with the audible material and ignores every jump of the real
     * playhead (a loop wrap, a hot cue, a seek).  Releasing the slip mode
     * snaps the real playhead to the hidden one, so the deck continues where
     * the track would have been.
     *
     * The audio callback applies the change, so it takes effect within one
     * block.  The setter itself is a plain atomic store and therefore
     * realtime-safe.
     */
    void set_slip(bool enabled) noexcept;

    /** True while the slip mode is engaged. */
    bool slip_enabled() const noexcept;

    /** The hidden playhead of the slip mode (output frames). */
    uint64_t slip_frame() const noexcept;

    // --- jog bend and vinyl brake ----------------------------------------
    //
    // The two controls of the platter.  The jog bend multiplies the
    // effective playback speed of the deck without touching the tempo
    // ratio of the user; the vinyl brake is a deceleration ramp that
    // pauses the deck at its end.

    /**
     * Set the jog bend of the deck.
     *
     * The value is clamped to the accepted range (0.5 … 1.5); 1.0 means
     * that the platter is not touched and the deck plays at the speed of
     * its tempo ratio.  Realtime-safe: the value is written to an atomic
     * and read by the audio callback.
     */
    void set_jog_bend(float ratio) noexcept { platter_.set_bend(ratio); }

    /** The current jog bend of the deck (1.0 = neutral). */
    float jog_bend() const noexcept { return platter_.bend(); }

    /**
     * Start the vinyl brake of the deck.
     *
     * The deck decelerates from its current speed to a stop over
     * `duration_ms` (clamped to 50 … 4000 ms) and pauses itself when the
     * ramp ends.  The signal fades out at the end of the ramp, so the
     * pause does not click.  The ramp is reset afterwards, so the next
     * play starts at the normal speed again.
     *
     * Returns false when the deck holds no material — there is nothing to
     * brake.
     */
    bool start_vinyl_brake(uint32_t duration_ms) noexcept;

    /** True while the vinyl brake of the deck runs. */
    bool vinyl_braking() const noexcept { return platter_.braking(); }

    // ------------------------------------------------------------------
    // Realtime-safe setters  (called from the audio callback)
    // ------------------------------------------------------------------

    /** The channel fader is applied by the deck chain. */
    void set_gain(float v)         noexcept { chain_.set_fader_gain(v);   }
    void set_pitch(float v)        noexcept { state_.pitch.store(v);      }
    float get_pitch()         const noexcept { return state_.pitch.load(); }
    void set_stem_gain(int s, float v) noexcept {
        if (s >= 0 && s < 4) state_.stem_gain[s].store(v);
    }
    void set_playing(bool v)           noexcept { state_.playing.store(v);  }

    // --- key lock / master tempo (DECK-006) -----------------------------
    //
    // With the key lock released the deck plays vinyl-style: a pitch change
    // alters the speed *and* the pitch.  With the key lock engaged the deck
    // changes the tempo only; the musical key is preserved by the
    // time-stretcher.

    /** Engage or release the key lock (master tempo) of the deck. */
    void set_key_lock(bool v) noexcept {
        const bool previous = state_.key_lock.load(std::memory_order_relaxed);
        state_.key_lock.store(v, std::memory_order_relaxed);
        // The time-stretcher holds frames of the old mode; it has to start
        // over.  The audio callback performs the reset, so no shared state
        // is touched from the control thread.
        if (previous != v) key_lock_reset_pending_.store(true, std::memory_order_relaxed);
    }

    /** True while the key lock is engaged. */
    bool is_key_lock() const noexcept {
        return state_.key_lock.load(std::memory_order_relaxed);
    }

    // --- equaliser and filter (MIXER-001, MIXER-002) -------------------

    void set_eq_gain(int band, float linear_gain) noexcept {
        chain_.set_eq_gain(band, linear_gain);
    }
    void set_eq_kill(int band, bool killed) noexcept {
        chain_.set_eq_kill(band, killed);
    }
    void set_filter(float amount) noexcept {
        chain_.set_filter_amount(amount);
    }
    void set_filter_resonance(double q) noexcept {
        chain_.set_filter_resonance(q);
    }

    // --- channel trim ---------------------------------------------------
    //
    // The trim is the gain of the whole channel.  It sits in front of the
    // equaliser, the channel filter and the DJ effects, so it scales the
    // deck output and the pre-fader tap of the cue bus alike.

    /** Set the channel trim of the deck (linear gain, 0.25 … 2.0). */
    void set_trim(float linear_gain) noexcept {
        chain_.set_trim(linear_gain);
    }

    /** Current channel trim of the deck (linear gain, 1.0 = 0 dB). */
    float trim() const noexcept {
        return chain_.trim();
    }

    /**
     * The chain of the deck (equaliser, filter, fader, DJ effects).
     *
     * The chain is handed out as a constant reference: the control thread may
     * read the state of the chain, but only the setters of this class change
     * it.
     */
    const DeckChain& chain() const noexcept {
        return chain_;
    }

    /** Change the ramp time of every continuous parameter of the chain. */
    void set_smoothing_ms(double ms) noexcept {
        smoothing_ms_ = ms;
        chain_.set_smoothing_ms(ms);
    }

    // --- DJ effects (echo and reverb) -----------------------------------

    /** Set the stereo echo of the deck (wet, feedback, delay in milliseconds). */
    void set_fx_echo(float wet, float feedback, float delay_ms) noexcept {
        chain_.set_fx_echo(wet, feedback, delay_ms);
    }

    /** Set the stereo reverb of the deck (wet mix and decay). */
    void set_fx_reverb(float wet, float decay) noexcept {
        chain_.set_fx_reverb(wet, decay);
    }

    /** Set the stereo flanger of the deck. */
    void set_fx_flanger(float wet, float rate_hz, float depth, float feedback) noexcept {
        chain_.set_fx_flanger(wet, rate_hz, depth, feedback);
    }

    /** Set the stereo phaser of the deck. */
    void set_fx_phaser(float wet, float rate_hz, float depth, float feedback) noexcept {
        chain_.set_fx_phaser(wet, rate_hz, depth, feedback);
    }

    // ------------------------------------------------------------------
    // Audio callback API  (called from the RT thread only)
    // ------------------------------------------------------------------

    /**
     * Mix `frames` stereo frames into `out` (interleaved L/R floats).
     *
     * Applies the stem gains and the deck chain (equaliser, filter, fader).
     * Returns the number of frames actually mixed (may be less if the buffer
     * runs dry — caller should zero-fill the rest).
     *
     * @param out           The frames are added to this buffer.
     * @param frames        Number of stereo frames to mix.
     * @param pre_fader_out Optional buffer that receives the post-equaliser,
     *                      post-filter but PRE-FADER stereo samples of the
     *                      frames that were mixed.  It must hold at least
     *                      `frames * 2` values; the frames the deck could not
     *                      deliver are written as silence.  When it is null
     *                      the tap is skipped (AUDIO-009).
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    uint32_t mix_into(float* out, uint32_t frames, float* pre_fader_out = nullptr) noexcept;

    /**
     * Mix `frames` frames with the key lock engaged.
     *
     * The deck reads `tempo_ratio` times more source frames than it emits
     * and rebuilds them with the time-stretcher, so the tempo changes and
     * the pitch does not.
     */
    uint32_t mix_into_key_locked(float* out, uint32_t frames,
                                 float* pre_fader_out = nullptr) noexcept;

    /**
     * Take `wanted` source frames out of the ring buffers and hand them to
     * the time-stretcher.
     *
     * Returns the number of frames that were taken; it is smaller than
     * `wanted` when the buffers hold less material.
     */
    uint32_t pull_source_frames(uint32_t wanted) noexcept;

    bool is_playing()  const noexcept { return state_.playing.load(); }
    bool is_loaded()   const noexcept { return loaded_.load();        }

    // ------------------------------------------------------------------
    // Meters and diagnostics
    // ------------------------------------------------------------------

    /** Peak level of the deck output (after equaliser, filter and fader). */
    float peak_left()  const noexcept { return chain_.peak_left();  }
    float peak_right() const noexcept { return chain_.peak_right(); }

    /** Number of buffer underruns since the deck was loaded. */
    uint64_t underrun_count() const noexcept {
        return underruns_.load(std::memory_order_relaxed);
    }

    /**
     * Wait until the deck buffer holds at least `frames` frames.
     *
     * Control thread only — it sleeps and therefore must never be called
     * from the audio callback.  Returns false on timeout.
     */
    bool wait_until_buffered(uint32_t frames, uint32_t timeout_ms) const;

private:
    /** Background thread that keeps the ring buffer full. */
    void prefetch_loop();

    /**
     * How long the prefetch thread sleeps before it refills.
     *
     * A playing deck whose buffers run low is refilled after 2 ms, so that
     * a fast consumer — an offline render or a fast playback — never finds
     * an empty buffer.  An idle deck sleeps the full 20 ms.
     */
    std::chrono::milliseconds prefetch_sleep_time() const;

    /**
     * Advance the playback position by `frames` consumed frames.
     *
     * Inside an active loop the position wraps around the out-point.
     */
    void advance_position(uint64_t frames) noexcept;

    // ------------------------------------------------------------------
    // Jog bend and vinyl brake  (audio callback only)
    // ------------------------------------------------------------------

    /**
     * Mix the frames of a deck that plays at a constant speed.
     *
     * The deck consumed `got_frames` source frames; they are interpolated
     * to `frames` output frames.  Realtime-safe: no allocation, no lock,
     * no I/O.
     */
    uint32_t mix_constant_rate(float* out, uint32_t frames, uint32_t got_frames,
                               float base_rate) noexcept;

    /**
     * Mix the frames of a braking deck.
     *
     * The brake changes the speed from frame to frame, so the position in
     * the source material is advanced frame by frame.  The gain of every
     * frame comes from the ramp, so the signal fades out at the end of
     * the ramp and the pause that follows cannot click.
     *
     * Realtime-safe: no allocation, no lock, no I/O.
     */
    uint32_t mix_braking_frames(float* out, uint32_t frames, uint32_t got_frames,
                                 float base_rate) noexcept;

    // ------------------------------------------------------------------
    // Slip mode  (audio callback only)
    // ------------------------------------------------------------------

    /**
     * Apply the requested slip state.
     *
     * Engaging the slip mode synchronises the hidden playhead with the real
     * one; releasing it (or leaving a loop) snaps the real playhead back to
     * the hidden one.  Realtime-safe: no allocation, no lock, no I/O.
     */
    void update_slip() noexcept;

    /** Snap the real playhead to the hidden playhead of the slip mode. */
    void snap_to_slip_frame() noexcept;

    /**
     * Ask the audio callback to snap the playhead to the hidden playhead.
     *
     * Used when a loop is left while the slip mode is engaged.  The snap
     * itself happens in the audio callback, so the control thread never
     * touches the playhead.
     */
    void request_slip_snap() noexcept;

    /**
     * Drop the buffered material that belongs to an old position.
     *
     * While the producer has not seeked to the new position yet, every
     * frame it decoded belongs to the old position and must not be played.
     */
    void drop_stale_material() noexcept;

    /**
     * Advance the hidden playhead of the slip mode.
     *
     * While the slip mode is engaged the hidden playhead follows the
     * material and ignores the loop wrap.  While it is off the hidden
     * playhead simply mirrors the real one.
     */
    void advance_slip(uint64_t frames, uint64_t playhead) noexcept;

    // ------------------------------------------------------------------
    // Cross-thread access control  (no locks, no allocation)
    // ------------------------------------------------------------------
    //
    // The decoders, the ring buffers and the metadata are shared between
    // three parties: the realtime audio callback (consumer), the prefetch
    // thread (producer) and the control thread (load / seek).
    //
    // They coordinate through a lock-free gate:
    //   * users_ counts the threads that are inside the shared-state region.
    //   * exclusive_ is raised by the control thread while it replaces the
    //     decoders or resets the ring buffers.
    //
    // The flag and the counter use sequentially consistent ordering, which
    // turns the handshake into a Dekker pattern: either the control thread
    // sees the counter and waits for the other thread to leave, or the
    // other thread sees the flag and backs out.  The audio callback never
    // takes a lock, never allocates and never blocks.

    /** Enter the shared-state region.  False while an exclusive op runs. */
    bool enter_shared_region() const noexcept;
    /** Leave the shared-state region. */
    void leave_shared_region() const noexcept;
    /** Wait until the shared state can be replaced (control thread only). */
    void acquire_exclusive() const noexcept;
    /** Give the shared state back to the consumer and the producer. */
    void release_exclusive() const noexcept;

    mutable std::atomic<bool>    exclusive_{false};
    mutable std::atomic<int32_t> users_{0};

    /**
     * Generation of the decoded stream.
     *
     * The producer raises it whenever the buffered frames become stale (a
     * seek) and the control thread raises it when the decoders are replaced
     * (a load).  The consumer watches it and drops the stale frames
     * instead of playing them.
     */
    std::atomic<uint64_t> stream_generation_{0};
    uint64_t              consumer_generation_{0};  // audio callback only

    DeckPlayState  state_;
    DeckChain      chain_;
    TimeStretch    stretcher_;   ///< Key-lock time-stretcher (DECK-006).
    std::unique_ptr<Decoder>  decoders_[4];
    RingBuffer<float, DECK_RING_CAP> rings_[4];

    AudioInfo                 audio_info_{};
    std::atomic<uint64_t>     position_{0};
    std::atomic<bool>         loaded_{false};
    std::atomic<bool>         has_stems_{false};
    std::atomic<bool>         eof_{false};
    std::atomic<uint64_t>     underruns_{0};
    std::atomic<bool>         primed_{false};

    // Cue points (DECK-003).
    std::atomic<uint64_t>     cue_frames_[defaults::CUE_SLOT_COUNT];
    std::atomic<bool>         cue_set_[defaults::CUE_SLOT_COUNT];

    // Loop region (DECK-004).
    std::atomic<uint64_t>     loop_start_{0};
    std::atomic<uint64_t>     loop_end_{0};
    std::atomic<bool>         loop_enabled_{false};

    // Slip mode: a hidden playhead that survives the jumps of the deck.
    std::atomic<bool>         slip_requested_{false};  ///< asked for by the UI
    std::atomic<bool>         slip_active_{false};     ///< applied by the callback
    std::atomic<uint64_t>     slip_frame_{0};          ///< the hidden playhead
    std::atomic<bool>         slip_snap_pending_{false};  ///< snap on the next block
    std::atomic<bool>         drop_stale_frames_{false};  ///< the producer seeks

    // Prefetch thread synchronisation.
    std::thread               prefetch_thread_;
    std::mutex                prefetch_mutex_;
    std::condition_variable   prefetch_cv_;
    std::atomic<bool>         prefetch_run_{false};
    std::atomic<bool>         seek_pending_{false};
    std::atomic<uint64_t>     seek_target_{0};

    double    smoothing_ms_{defaults::SMOOTHING_MS};

    // The sample rate of the deck.  It is written when a track is loaded
    // and read by the control thread (the brake) and by the render thread.
    std::atomic<uint32_t> sample_rate_{44100};

    // The jog bend and the vinyl brake of the platter.
    PlatterControl platter_;

    // Small mix scratch buffer (no alloc in callback).
    float scratch_[SCRATCH_FRAMES * 2]{};
    float stem_scratch_[SCRATCH_FRAMES * 2]{};
    float stretch_scratch_[SCRATCH_FRAMES * 2]{};

    // Set when the key lock was toggled; the audio callback resets the
    // time-stretcher, so the control thread never touches its state.
    std::atomic<bool>         key_lock_reset_pending_{false};
};

} // namespace phairdj
