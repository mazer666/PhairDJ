// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * deck_platter.hpp — The platter controls of a deck: jog bend and vinyl brake.
 *
 * A DJ turns the platter of a deck and lays the hand on it to stop the
 * record.  The two controls of this header belong to that hand:
 *
 *   - the *jog bend* multiplies the effective playback speed of the deck.
 *     It sits next to the tempo ratio and does not touch it, so the tempo
 *     slider of the user keeps its value while the platter is bent and
 *     gets its exact speed back when the hand leaves it.
 *   - the *vinyl brake* is a deceleration ramp: the deck slows down from
 *     its current speed to a stop over a given time and pauses itself when
 *     the ramp ends.  The signal fades out at the end of the ramp, so the
 *     pause does not click.
 *
 * Thread model:
 *   - Control thread: set_bend(), start_brake(), request_reset().
 *   - Render thread (the audio callback): begin_ramp(), next_step().
 *
 * The request of a brake travels through an atomic; the ramp itself belongs
 * to the render thread, which advances it frame by frame.  Nothing here
 * allocates, takes a lock or calls the system.
 */

#pragma once

#include "engine_defaults.hpp"

#include <atomic>
#include <cstdint>

namespace phairdj {

/**
 * The jog bend and the vinyl brake of one deck.
 */
class PlatterControl {
public:
    /**
     * One step of the brake ramp: the speed and the gain of one output frame.
     */
    struct RampStep {
        float speed;  ///< Multiplier of the playback speed (1.0 = normal).
        float gain;   ///< Gain of the frame (the fade-out at the end).
    };

    // ------------------------------------------------------------------
    // Control thread
    // ------------------------------------------------------------------

    /**
     * Set the jog bend of the deck.
     *
     * The value is clamped to the accepted range (0.5 … 1.5).  The write is
     * atomic, so the audio callback picks it up within one block.
     */
    void set_bend(float ratio) noexcept;

    /** The current jog bend of the deck (1.0 = neutral). */
    float bend() const noexcept;

    /**
     * Ask for a brake ramp of `frames` output frames.
     *
     * `fade_frames` is the length of the fade-out at the end of the ramp.
     * A request that arrives while a ramp runs replaces that ramp.
     */
    void start_brake(uint32_t frames, uint32_t fade_frames) noexcept;

    /**
     * Ask the render thread to reset the ramp.
     *
     * The deck calls this when it starts playing: a brake that was
     * interrupted must not slow the next playback down.
     */
    void request_reset() noexcept;

    /**
     * Drop a brake request that was not picked up yet.
     *
     * The deck calls this when a new track is loaded: the brake of the old
     * track must not slow the new one down.
     */
    void clear_request() noexcept;

    // ------------------------------------------------------------------
    // Render thread  (the audio callback)
    // ------------------------------------------------------------------

    /**
     * Take over a pending brake request and start the ramp.
     *
     * Returns true when a ramp is running afterwards.  The call is
     * realtime-safe: it only reads and writes the members of the object.
     */
    bool begin_ramp() noexcept;

    /** True while the ramp runs. */
    bool braking() const noexcept { return brake_running_; }

    /**
     * The next step of the ramp: the speed and the gain of one output frame.
     *
     * The call advances the ramp by one frame.  When the ramp ends, the
     * step reports a speed of 0.0 and a gain of 0.0, the ramp is reset and
     * finished() reports true afterwards.
     */
    RampStep next_step() noexcept;

    /** True when the ramp reached its end and was reset. */
    bool finished() const noexcept { return brake_finished_; }

private:
    /** The jog bend: the multiplier of the effective playback speed. */
    std::atomic<float> bend_{defaults::JOG_BEND_DEFAULT};

    /** A brake request is waiting for the render thread. */
    std::atomic<bool> brake_requested_{false};

    /** Length of the requested ramp, in output frames. */
    std::atomic<uint32_t> brake_request_frames_{0};

    /** Length of the fade-out of the requested ramp, in output frames. */
    std::atomic<uint32_t> brake_request_fade_frames_{0};

    /** The ramp is reset before the next playback. */
    std::atomic<bool> brake_reset_pending_{false};

    // The members below belong to the render thread; the two flags are
    // atomic, because the control thread reads them.
    std::atomic<bool> brake_running_{false};
    std::atomic<bool> brake_finished_{false};
    uint32_t brake_total_frames_{0};
    uint32_t brake_fade_frames_{0};
    uint32_t brake_done_frames_{0};
};

} // namespace phairdj
