// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * preview.hpp — Library preview: audition a track from the library.
 *
 * The preview player is a monitor instrument: it plays one track of the
 * library so that the DJ can hear it before loading it onto a deck.  It is
 * mixed into the cue bus and into nothing else — the house output never
 * carries the preview, and neither deck is disturbed by it.  The preview
 * therefore follows the fate of the cue bus: it is heard through the cue
 * output stream, the second output device of the engine.
 *
 * Thread model:
 *   - Control thread: decodes the file and publishes the result.
 *   - Audio callback: plays the preview and mixes it into the cue bus.
 *
 * The handoff between the two threads follows the quiesce pattern of the
 * sampler: the control thread publishes an immutable buffer through an
 * atomic pointer and retires the previous one.  A retired buffer is only
 * freed after the audio callback has finished a block that started with the
 * newer buffer — so the callback never reads a buffer that is gone.
 *
 * The audio callback itself allocates nothing, locks nothing and performs no
 * system call: every parameter is an atomic, every buffer is allocated by the
 * control thread.
 */

#pragma once

#include "engine_defaults.hpp"

#include <atomic>
#include <cstdint>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

namespace phairdj {

/**
 * The decoded audio of one preview.
 *
 * The data is immutable once it is published: the callback reads it without
 * any synchronisation beyond the atomic pointer that carries it.
 */
struct PreviewData {
    std::vector<float> samples;  ///< Interleaved stereo floats (two per frame).
    uint64_t           frames = 0; ///< Number of frames in `samples`.
};

/**
 * The player of the library preview.
 *
 * Only one preview plays at a time: starting a new one replaces the running
 * preview cleanly.
 */
class PreviewPlayer {
public:
    explicit PreviewPlayer(uint32_t sample_rate);

    PreviewPlayer(const PreviewPlayer&)            = delete;
    PreviewPlayer& operator=(const PreviewPlayer&) = delete;

    // ------------------------------------------------------------------
    // Control thread
    // ------------------------------------------------------------------

    /**
     * Decode `path` and play it from the beginning.
     *
     * The file is decoded to interleaved stereo floats at the sample rate of
     * the engine.  Only the beginning of the track is decoded — the preview
     * is an audition, not a playback (see `defaults::PREVIEW_MAX_SECONDS`).
     *
     * The call blocks; it belongs on the control thread, never in the audio
     * callback.
     *
     * @return False when the file cannot be decoded or holds no audio.
     */
    bool start(const std::string& path);

    /** Stop the preview immediately; the cue bus falls silent at once. */
    void stop();

    /** True while the preview plays. */
    bool is_previewing() const;

    // ------------------------------------------------------------------
    // Audio callback
    // ------------------------------------------------------------------

    /**
     * Mix the preview into `out` (interleaved stereo).
     *
     * The preview adds its signal to what is already in `out`.  A preview
     * that reaches the end of the decoded audio stops.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void mix_into(float* out, uint32_t frames) noexcept;

private:
    /** A preview buffer that the callback may still read. */
    struct RetiredPreview {
        std::unique_ptr<PreviewData> data;
        uint64_t                    generation = 0;
    };

    /** Free the retired buffers the callback does not read any more. */
    void collect_retired();

    /** The published preview; only the control thread replaces it. */
    std::atomic<const PreviewData*> data{nullptr};

    /** Generation of the published preview; grows with every start. */
    std::atomic<uint64_t> generation{0};

    /**
     * The generation the audio callback has finished a block with.
     *
     * The control thread uses it as the quiesce point: a retired buffer is
     * free once the callback has moved past its generation.
     */
    std::atomic<uint64_t> callback_generation{0};

    std::atomic<bool>   playing{false};
    std::atomic<uint64_t> position{0};

    /** The owner of the currently published buffer. */
    std::unique_ptr<PreviewData> current;

    /** The retired buffers, waiting for the quiesce point. */
    std::vector<RetiredPreview> retired;

    /** Guards `current` and `retired` — control thread only. */
    std::mutex control_mutex;

    uint32_t sample_rate;
};

} // namespace phairdj
