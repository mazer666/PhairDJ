// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * time_stretch.hpp — Real-time safe stereo time-stretcher (WSOLA).
 *
 * The stretcher changes the *tempo* of a signal without changing its
 * *pitch*.  It is the engine behind the key-lock mode of a deck: the
 * playback consumes `ratio` times more source frames than it produces, and
 * the time-compressed content is rebuilt with overlap-add so that the
 * musical key survives the change.
 *
 * Algorithm (WSOLA — Waveform Similarity Overlap-Add):
 *
 *   - The source is cut into grains of `GRAIN_FRAMES` frames.
 *   - Every grain is windowed with a periodic Hann window and added into an
 *     overlap-add buffer at a synthesis hop of `SYNTH_HOP` frames.  Two
 *     consecutive Hann windows at a hop of half the window length sum to
 *     exactly 1.0, so the rebuilt signal has no amplitude ripple.
 *   - The synthesis hop is fixed; the *analysis* hop is `ratio` times
 *     longer.  A ratio of 1.25 therefore consumes 1.25 source frames per
 *     output frame — the tempo changes — while the windowing keeps the
 *     waveform, and with it the pitch, intact.
 *   - Before a grain is placed, the source is searched in a small window
 *     around the nominal position for the offset whose content best
 *     continues the previous grain.  Without that search the grains would
 *     overlap out of phase and the output would show a modulation at the
 *     grain rate; with it the overlap is smooth (this is the "waveform
 *     similarity" part of WSOLA).
 *
 * Realtime-safety guarantee:
 *   - Every buffer is allocated in the constructor and never resized.
 *   - `push()` and `process()` allocate nothing, take no lock and perform
 *     no system call.  They only write into pre-allocated memory.
 *   - `process()` is the only method the audio callback calls.
 */

#pragma once

#include <cstdint>
#include <vector>

namespace phairdj {

class TimeStretch {
public:
    // ------------------------------------------------------------------
    // Geometry of the algorithm  (all values in frames)
    // ------------------------------------------------------------------

    /** Length of one grain; the window covers exactly this many frames. */
    static constexpr uint32_t GRAIN_FRAMES = 2048;

    /** Distance between two grains in the output (half a grain). */
    static constexpr uint32_t SYNTH_HOP = GRAIN_FRAMES / 2;

    /** Search radius of the similarity search, in frames. */
    static constexpr uint32_t SEARCH_RADIUS = 128;

    /** Frames the source buffer holds (must exceed the search window). */
    static constexpr uint32_t INPUT_CAPACITY = 8192;

    /** Frames the overlap-add buffer holds. */
    static constexpr uint32_t OLA_CAPACITY = 4096;

    /** Frames that may wait in the output buffer before no grain is added. */
    static constexpr uint32_t MAX_PENDING_FRAMES = 2 * SYNTH_HOP;

    // ------------------------------------------------------------------
    // Construction and configuration
    // ------------------------------------------------------------------

    TimeStretch();

    TimeStretch(const TimeStretch&) = delete;
    TimeStretch& operator=(const TimeStretch&) = delete;

    /**
     * Set the tempo ratio.
     *
     * 1.0 = unchanged tempo, 1.25 = 25 % faster, 0.8 = 20 % slower.
     * The value is clamped to the range the engine accepts.
     */
    void set_ratio(float ratio) noexcept;

    /** The tempo ratio the stretcher currently works with. */
    float ratio() const noexcept { return ratio_; }

    /**
     * Drop every buffered frame and start over.
     *
     * Used after a seek or a load, when the buffered audio belongs to a
     * different part of the track.  Realtime-safe: it only clears memory.
     */
    void reset() noexcept;

    // ------------------------------------------------------------------
    // Realtime API
    // ------------------------------------------------------------------

    /** Source frames the stretcher can still accept. */
    uint32_t free_input_frames() const noexcept;

    /**
     * Source frames that are still missing before the next grain can be
     * built.  The caller feeds exactly this many frames when it can.
     */
    uint32_t missing_input() const noexcept;

    /**
     * Append interleaved stereo frames to the source buffer.
     *
     * Returns the number of frames accepted (≤ `frame_count`); the rest is
     * dropped, because the buffer is full.
     */
    uint32_t push(const float* frames, uint32_t frame_count) noexcept;

    /**
     * Build and emit output frames into `out` (interleaved stereo).
     *
     * Returns the number of frames written (≤ `out_frames`).  The method
     * adds grains to the overlap-add buffer as long as the source holds
     * enough data and the output buffer has room.
     *
     * Realtime-safe: no allocation, no lock, no system call.
     */
    uint32_t process(float* out, uint32_t out_frames) noexcept;

    /** True once the stretcher has produced at least one frame. */
    bool primed() const noexcept { return grain_count_ > 0; }

    /** Number of source frames the stretcher has taken in so far. */
    uint64_t source_frames() const noexcept { return input_end_; }

private:
    /** Source frame at an absolute index (stereo, two consecutive floats). */
    const float* source_frame(uint64_t index) const noexcept {
        return &input_[static_cast<std::size_t>(index % INPUT_CAPACITY) * 2];
    }

    /** Absolute source index the next grain needs. */
    uint64_t input_target() const noexcept;

    /** Offset of the grain that continues the previous one best. */
    int32_t search_offset(uint64_t nominal) const noexcept;

    /** Window one grain and add it into the overlap-add buffer. */
    void add_grain(int64_t source_start) noexcept;

    /** Hand finished frames to the caller and clear them in the buffer. */
    uint32_t emit(float* out, uint32_t offset, uint32_t count) noexcept;

    // Buffers (allocated once, in the constructor).
    std::vector<float> window_;   ///< Periodic Hann window, GRAIN_FRAMES long.
    std::vector<float> input_;    ///< Source ring buffer, INPUT_CAPACITY frames.
    std::vector<float> ola_;      ///< Overlap-add ring buffer, OLA_CAPACITY frames.

    double ratio_{1.0};

    uint32_t analysis_hop_{SYNTH_HOP};  ///< Source frames per output frame.

    uint64_t input_end_{0};      ///< Number of source frames taken in.
    uint64_t discard_pos_{0};    ///< Oldest source frame still kept.
    uint64_t analysis_pos_{0};   ///< Nominal source position of the next grain.
    uint64_t grain_count_{0};    ///< Number of grains placed so far.
    uint64_t emit_pos_{0};       ///< Output frame the caller receives next.

    int64_t  prev_source_{0};    ///< Source position of the previous grain.
    bool     has_prev_{false};   ///< True once a grain has been placed.
};

} // namespace phairdj
