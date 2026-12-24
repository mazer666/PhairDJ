// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * recorder.hpp — Master mix recorder: lock-free capture and WAV writer.
 *
 * The recorder writes the master output of the mixer to a WAV file.  The
 * audio callback must not touch the file system, so the capture is split in
 * two halves:
 *
 *   - The audio callback copies the master frames into a pre-allocated
 *     single-producer / single-consumer ring buffer.  The copy is a memcpy
 *     and two atomic index updates: no allocation, no lock, no system call.
 *     When the ring buffer is full the frames are dropped and counted
 *     instead of blocking the callback.
 *   - A writer thread drains the ring buffer and writes the file with
 *     libsndfile.  It owns the file handle and closes it when the recording
 *     stops.
 *
 * The ring buffer is allocated when the recording starts — before the
 * `active_` flag is raised — and it is released with the recorder.  The
 * audio callback therefore never allocates.
 *
 * Thread model:
 *   - Control thread: starts and stops the recording, opens the file.
 *   - Audio callback: pushes the master frames into the ring buffer.
 *   - Writer thread: drains the ring buffer into the file.
 */

#pragma once

#include "engine_defaults.hpp"

#include <atomic>
#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace phairdj {

/** Why a recorder operation failed. */
enum class RecorderError {
    None = 0,         /**< The operation succeeded. */
    AlreadyRecording, /**< A recording is already running. */
    IoError,          /**< The file could not be opened or written. */
    Internal,         /**< The writer thread failed unexpectedly. */
};

/**
 * The single-producer / single-consumer ring buffer of the recorder.
 *
 * The producer is the audio callback, the consumer is the writer thread.
 * The memory is allocated by `allocate()` before the capture starts and is
 * never resized while a capture runs, so both sides only ever touch memory
 * that already exists.
 */
class CaptureRing {
public:
    /**
     * Allocate the buffer for at least `capacity_samples` samples.
     *
     * The capacity is rounded up to a power of two, so the index is masked
     * instead of being taken modulo.  Only the control thread calls this,
     * and only while no capture runs.
     */
    void allocate(std::size_t capacity_samples);

    /** Drop the content and start at the beginning again. */
    void clear() noexcept;

    /**
     * Copy up to `count` samples from `src` into the buffer.
     *
     * Producer side: only the audio callback may call this.  Returns the
     * number of samples that were copied; a short count means the buffer
     * was (nearly) full.
     */
    std::size_t push(const float* src, std::size_t count) noexcept;

    /**
     * Copy up to `count` samples from the buffer into `dst`.
     *
     * Consumer side: only the writer thread may call this.  Returns the
     * number of samples that were copied.
     */
    std::size_t pop(float* dst, std::size_t count) noexcept;

    /** True when the buffer holds no sample. */
    bool empty() const noexcept {
        return read_available() == 0;
    }

    /** Number of samples that are ready to be read. */
    std::size_t read_available() const noexcept {
        const std::size_t write = write_index_.load(std::memory_order_acquire);
        const std::size_t read = read_index_.load(std::memory_order_relaxed);
        return write - read;
    }

private:
    /** The sample memory; allocated before the capture starts. */
    std::unique_ptr<float[]> buffer_;

    /** Capacity of `buffer_` in samples; a power of two. */
    std::atomic<std::size_t> capacity_{0};

    /** Index of the next sample the producer writes. */
    std::atomic<std::size_t> write_index_{0};

    /** Index of the next sample the consumer reads. */
    std::atomic<std::size_t> read_index_{0};
};

/**
 * The master mix recorder.
 *
 * One recorder belongs to one engine.  It captures the master output of the
 * mixer and writes it to a WAV file (24 bit PCM, stereo).
 */
class Recorder {
public:
    /** Create a recorder for a stream of `sample_rate` Hz. */
    explicit Recorder(uint32_t sample_rate);

    /** Stop a running recording and release the file. */
    ~Recorder();

    Recorder(const Recorder&) = delete;
    Recorder& operator=(const Recorder&) = delete;

    // ------------------------------------------------------------------
    // Control thread
    // ------------------------------------------------------------------

    /**
     * Start a recording into `path`.
     *
     * The file is opened in the WAV format (24 bit PCM, stereo) at the
     * sample rate of the engine.  The ring buffer is allocated before the
     * capture is activated, so the audio callback never allocates.
     *
     * @return RecorderError::AlreadyRecording when a recording already
     *         runs, RecorderError::IoError when the file cannot be opened.
     */
    RecorderError start(const std::string& path);

    /**
     * Stop the recording, write the remaining frames and close the file.
     *
     * Stopping a recorder that does not record is safe: the call reports
     * the numbers of the last recording and changes nothing.
     *
     * @param out_frames_written  Number of frames written to the file.
     * @param out_dropped_frames  Number of frames the capture had to drop.
     */
    RecorderError stop(uint64_t* out_frames_written, uint64_t* out_dropped_frames);

    // ------------------------------------------------------------------
    // Status
    // ------------------------------------------------------------------

    /** True while a recording runs. */
    bool is_recording() const noexcept {
        return active_.load(std::memory_order_seq_cst);
    }

    /** Frames of the master output captured since the recording started. */
    uint64_t recorded_frames() const noexcept {
        return captured_frames_.load(std::memory_order_relaxed);
    }

    /** Frames the capture had to drop because the writer fell behind. */
    uint64_t dropped_frames() const noexcept {
        return dropped_frames_.load(std::memory_order_relaxed);
    }

    /** Frames written to the file so far. */
    uint64_t frames_written() const noexcept {
        return written_frames_.load(std::memory_order_relaxed);
    }

    /** Sample rate of the recordings. */
    uint32_t sample_rate() const noexcept { return sample_rate_; }

    // ------------------------------------------------------------------
    // Audio callback
    // ------------------------------------------------------------------

    /**
     * Capture `frames` interleaved stereo frames of the master output.
     *
     * Frames that do not fit into the ring buffer are dropped and counted;
     * the callback never blocks on the writer thread.
     *
     * Realtime-safe: no allocation, no locks, no I/O.
     */
    void push(const float* interleaved, uint32_t frames) noexcept;

private:
    /** Move the frames of the ring buffer into the file. */
    bool drain_ring(std::vector<float>& scratch);

    /** The body of the writer thread. */
    void writer_loop();

    /** Sample rate of the recordings. */
    const uint32_t sample_rate_;

    /** The capture ring buffer between the callback and the writer. */
    CaptureRing ring_;

    /** True while the capture is running. */
    std::atomic<bool> active_{false};

    /** Number of captures that are currently in flight. */
    std::atomic<uint32_t> in_flight_{0};

    /** Frames the audio callback handed to the ring buffer. */
    std::atomic<uint64_t> captured_frames_{0};

    /** Frames the capture had to drop. */
    std::atomic<uint64_t> dropped_frames_{0};

    /** Frames the writer thread wrote into the file. */
    std::atomic<uint64_t> written_frames_{0};

    /** True when libsndfile reported a write error. */
    std::atomic<bool> write_failed_{false};

    /** Serialises the start and the stop of a recording. */
    std::mutex transition_mutex_;

    /** Guards the writer flag of the writer thread. */
    std::mutex writer_mutex_;

    /** Wakes the writer thread up. */
    std::condition_variable wakeup_;

    /** True when the writer thread shall finish. */
    bool writer_stop_ = false;

    /** The writer thread; joinable while a recording runs. */
    std::thread writer_;

    /**
     * The file the writer thread writes to; owned by the writer thread.
     *
     * The handle is kept as an opaque pointer so that this header does not
     * pull the sndfile types into every translation unit of the engine.
     */
    void* file_ = nullptr;
};

} // namespace phairdj
