// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * sampler.hpp — Performance sampler: four stereo sample pads.
 *
 * The sampler is an instrument, not a deck: a pad holds one short sample
 * that is played on demand (a sound effect, a loop of a phrase, a vocal
 * chop).  The pads are mixed into the master bus before the peak limiter,
 * so a sampler hit never pushes the master output into clipping.
 *
 * Thread model:
 *   - Control thread: decodes the file of a pad and publishes the result.
 *   - Audio callback: plays the pads and mixes them into the master bus.
 *
 * The handoff between the two threads follows the quiesce pattern of the
 * deck: the control thread publishes an immutable sample buffer through an
 * atomic pointer and retires the previous one.  A retired buffer is only
 * freed after the audio callback has finished a block that started with the
 * newer buffer — so the callback never reads a buffer that is gone.
 *
 * The audio callback itself allocates nothing, locks nothing and performs no
 * system call: every parameter is an atomic, every buffer is allocated by
 * the control thread.
 */

#pragma once

#include "engine_defaults.hpp"

#include <array>
#include <atomic>
#include <cstdint>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

namespace phairdj {

/**
 * The decoded audio of one pad.
 *
 * The data is immutable once it is published: the callback reads it without
 * any synchronisation beyond the atomic pointer that carries it.
 */
struct SampleData {
    std::vector<float> samples;  ///< Interleaved stereo floats (two per frame).
    uint64_t           frames = 0; ///< Number of frames in `samples`.
};

/**
 * The performance sampler.
 *
 * Four pads share one instance.  Each pad keeps its own sample, gain, loop
 * flag and playback position.
 */
class Sampler {
public:
    explicit Sampler(uint32_t sample_rate);

    // ------------------------------------------------------------------
    // Control thread
    // ------------------------------------------------------------------

    /**
     * Decode `path` into the pad `slot`.
     *
     * The file is decoded to interleaved stereo floats at the sample rate of
     * the engine.  The call blocks; it belongs on the control thread, never
     * in the audio callback.
     *
     * @return False when the slot is out of range or the file cannot be
     *         decoded.
     */
    bool load(int slot, const std::string& path);

    /**
     * Start the pad `slot` from the beginning.
     *
     * @return False when the slot is out of range or holds no sample.
     */
    bool trigger(int slot);

    /** Stop the pad `slot` immediately. */
    void stop(int slot);

    /** Set the linear gain of a pad; the value is clamped to 0.0 … 2.0. */
    void set_gain(int slot, float gain);

    /** Enable or disable the loop of a pad. */
    void set_loop(int slot, bool enabled);

    /** True while the pad plays. */
    bool is_playing(int slot) const;

    /** True when the pad holds a sample. */
    bool is_loaded(int slot) const;

    // ------------------------------------------------------------------
    // Audio callback
    // ------------------------------------------------------------------

    /**
     * Mix the playing pads into `out` (interleaved stereo).
     *
     * The pads add their signal to what is already in `out`.  A pad that
     * reaches the end of its sample stops — unless its loop is engaged, then
     * it wraps to the beginning.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void mix_into(float* out, uint32_t frames) noexcept;

private:
    /** The state of one pad. */
    struct Pad {
        /** The published sample; only the control thread replaces it. */
        std::atomic<const SampleData*> data{nullptr};

        /** Generation of the published sample; grows with every load. */
        std::atomic<uint64_t> generation{0};

        /**
         * The generation the audio callback has finished a block with.
         *
         * The control thread uses it as the quiesce point: a retired buffer
         * is free once the callback has moved past its generation.
         */
        std::atomic<uint64_t> callback_generation{0};

        std::atomic<bool>  playing{false};
        std::atomic<bool>  loop{false};
        std::atomic<float> gain{1.0f};

        /** The playback position in frames. */
        std::atomic<uint64_t> position{0};
    };

    /** A sample buffer that the callback may still read. */
    struct RetiredSample {
        std::unique_ptr<SampleData> data;
        uint64_t                    generation = 0;
    };

    /** Free the retired buffers the callback does not read any more. */
    void collect_retired(Pad& pad, int slot);

    std::array<Pad, defaults::SAMPLER_SLOT_COUNT> pads_;

    /** The owner of the currently published buffer of every pad. */
    std::array<std::unique_ptr<SampleData>, defaults::SAMPLER_SLOT_COUNT> current_;

    /** The retired buffers of every pad, waiting for the quiesce point. */
    std::array<std::vector<RetiredSample>, defaults::SAMPLER_SLOT_COUNT> retired_;

    /** Guards `current_` and `retired_` — control thread only. */
    std::mutex control_mutex_;

    uint32_t sample_rate_;
};

} // namespace phairdj
