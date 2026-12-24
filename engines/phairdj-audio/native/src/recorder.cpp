// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * recorder.cpp — Master mix recorder: lock-free capture and WAV writer.
 */

#include "recorder.hpp"

#include <sndfile.h>

#include <algorithm>
#include <chrono>
#include <cstring>

namespace phairdj {

// ---------------------------------------------------------------------------
// CaptureRing
// ---------------------------------------------------------------------------

void CaptureRing::allocate(std::size_t capacity_samples) {
    // The capacity is a power of two: the index is masked instead of being
    // taken modulo.
    std::size_t capacity = 1;
    while (capacity < capacity_samples) capacity <<= 1;

    // The samples are written before they are read, so the memory does not
    // need to be initialised.
    buffer_ = std::unique_ptr<float[]>(new float[capacity]);
    capacity_.store(capacity, std::memory_order_release);
    clear();
}

void CaptureRing::clear() noexcept {
    write_index_.store(0, std::memory_order_relaxed);
    read_index_.store(0, std::memory_order_relaxed);
}

std::size_t CaptureRing::push(const float* src, std::size_t count) noexcept {
    const std::size_t capacity = capacity_.load(std::memory_order_acquire);
    if (capacity == 0 || count == 0 || src == nullptr) return 0;

    const std::size_t write = write_index_.load(std::memory_order_relaxed);
    const std::size_t read = read_index_.load(std::memory_order_acquire);
    const std::size_t free_slots = capacity - (write - read);
    const std::size_t n = std::min(count, free_slots);
    if (n == 0) return 0;

    // The buffer wraps around; both halves are copied.
    const std::size_t offset = write & (capacity - 1);
    const std::size_t first = std::min(n, capacity - offset);
    std::memcpy(buffer_.get() + offset, src, first * sizeof(float));
    if (n > first) {
        std::memcpy(buffer_.get(), src + first, (n - first) * sizeof(float));
    }

    write_index_.store(write + n, std::memory_order_release);
    return n;
}

std::size_t CaptureRing::pop(float* dst, std::size_t count) noexcept {
    const std::size_t capacity = capacity_.load(std::memory_order_acquire);
    if (capacity == 0 || count == 0 || dst == nullptr) return 0;

    const std::size_t read = read_index_.load(std::memory_order_relaxed);
    const std::size_t write = write_index_.load(std::memory_order_acquire);
    const std::size_t filled = write - read;
    const std::size_t n = std::min(count, filled);
    if (n == 0) return 0;

    const std::size_t offset = read & (capacity - 1);
    const std::size_t first = std::min(n, capacity - offset);
    std::memcpy(dst, buffer_.get() + offset, first * sizeof(float));
    if (n > first) {
        std::memcpy(dst + first, buffer_.get(), (n - first) * sizeof(float));
    }

    read_index_.store(read + n, std::memory_order_release);
    return n;
}

// ---------------------------------------------------------------------------
// Recorder
// ---------------------------------------------------------------------------

Recorder::Recorder(uint32_t sample_rate)
    : sample_rate_(sample_rate > 0 ? sample_rate : 44100)
{
}

Recorder::~Recorder() {
    // A recording that still runs is finished here: the file is closed and
    // the writer thread is joined.
    stop(nullptr, nullptr);
}

RecorderError Recorder::start(const std::string& path) {
    std::lock_guard<std::mutex> transition_lock(transition_mutex_);

    if (active_.load(std::memory_order_seq_cst)) {
        return RecorderError::AlreadyRecording;
    }

    // The ring buffer is allocated before the capture is activated: from
    // the moment the callback may push, the memory already exists.
    const std::size_t ring_frames =
        static_cast<std::size_t>(sample_rate_) * defaults::RECORDER_RING_SECONDS;
    ring_.allocate(ring_frames * static_cast<std::size_t>(defaults::RECORDER_CHANNELS));

    captured_frames_.store(0, std::memory_order_relaxed);
    dropped_frames_.store(0, std::memory_order_relaxed);
    written_frames_.store(0, std::memory_order_relaxed);
    write_failed_.store(false, std::memory_order_relaxed);

    SF_INFO info{};
    info.samplerate = static_cast<int>(sample_rate_);
    info.channels = defaults::RECORDER_CHANNELS;
    info.format = SF_FORMAT_WAV | SF_FORMAT_PCM_24;

    SNDFILE* file = sf_open(path.c_str(), SFM_WRITE, &info);
    if (file == nullptr) {
        return RecorderError::IoError;
    }
    file_ = file;

    {
        std::lock_guard<std::mutex> writer_lock(writer_mutex_);
        writer_stop_ = false;
    }

    writer_ = std::thread(&Recorder::writer_loop, this);

    // The capture is activated last: from here on the audio callback may
    // push into the ring buffer.
    active_.store(true, std::memory_order_seq_cst);
    return RecorderError::None;
}

RecorderError Recorder::stop(uint64_t* out_frames_written, uint64_t* out_dropped_frames) {
    std::lock_guard<std::mutex> transition_lock(transition_mutex_);

    if (!active_.load(std::memory_order_seq_cst)) {
        // Stopping an idle recorder is safe: it reports the numbers of the
        // last recording and changes nothing.
        if (out_frames_written) {
            *out_frames_written = written_frames_.load(std::memory_order_relaxed);
        }
        if (out_dropped_frames) {
            *out_dropped_frames = dropped_frames_.load(std::memory_order_relaxed);
        }
        return RecorderError::None;
    }

    // The audio callback stops pushing.
    active_.store(false, std::memory_order_seq_cst);

    // The ring buffer may only be touched when no capture is in flight.
    while (in_flight_.load(std::memory_order_seq_cst) > 0) {
        std::this_thread::yield();
    }

    {
        std::lock_guard<std::mutex> writer_lock(writer_mutex_);
        writer_stop_ = true;
    }
    wakeup_.notify_all();

    if (writer_.joinable()) writer_.join();

    if (out_frames_written) {
        *out_frames_written = written_frames_.load(std::memory_order_relaxed);
    }
    if (out_dropped_frames) {
        *out_dropped_frames = dropped_frames_.load(std::memory_order_relaxed);
    }

    return write_failed_.load(std::memory_order_relaxed) ? RecorderError::IoError
                                                         : RecorderError::None;
}

void Recorder::push(const float* interleaved, uint32_t frames) noexcept {
    if (interleaved == nullptr || frames == 0) return;
    if (!active_.load(std::memory_order_seq_cst)) return;

    // The counter lets the control thread wait until no capture touches
    // the ring buffer any more.
    in_flight_.fetch_add(1, std::memory_order_seq_cst);

    if (!active_.load(std::memory_order_seq_cst)) {
        // The recording stopped between the two checks: the frames belong
        // to no recording and are dropped.
        in_flight_.fetch_sub(1, std::memory_order_seq_cst);
        return;
    }

    const std::size_t channels = static_cast<std::size_t>(defaults::RECORDER_CHANNELS);
    const std::size_t samples = static_cast<std::size_t>(frames) * channels;
    const std::size_t written = ring_.push(interleaved, samples);
    const std::size_t dropped_samples = samples - written;

    if (dropped_samples > 0) {
        dropped_frames_.fetch_add(dropped_samples / channels, std::memory_order_relaxed);
    }
    captured_frames_.fetch_add(frames - static_cast<uint32_t>(dropped_samples / channels),
                                std::memory_order_relaxed);

    in_flight_.fetch_sub(1, std::memory_order_seq_cst);
}

// ---------------------------------------------------------------------------
// Writer thread
// ---------------------------------------------------------------------------

void Recorder::writer_loop() {
    // The scratch buffer belongs to the writer thread; it is allocated
    // here, never in the audio callback.
    std::vector<float> scratch(static_cast<std::size_t>(defaults::RECORDER_WRITER_BLOCK_FRAMES) *
                               static_cast<std::size_t>(defaults::RECORDER_CHANNELS));

    while (true) {
        if (!drain_ring(scratch)) break;

        std::unique_lock<std::mutex> writer_lock(writer_mutex_);
        if (writer_stop_) break;
        // The writer waits with a timeout: the audio callback must not
        // carry the cost of a wake-up.
        wakeup_.wait_for(writer_lock, std::chrono::milliseconds(5));
    }

    // The frames that arrived in the meantime are written before the file
    // is closed.
    drain_ring(scratch);

    if (file_ != nullptr) {
        sf_close(static_cast<SNDFILE*>(file_));
        file_ = nullptr;
    }
}

bool Recorder::drain_ring(std::vector<float>& scratch) {
    while (true) {
        const std::size_t got = ring_.pop(scratch.data(), scratch.size());
        if (got == 0) return true;

        const sf_count_t frames =
            static_cast<sf_count_t>(got / static_cast<std::size_t>(defaults::RECORDER_CHANNELS));
        const sf_count_t written =
            sf_writef_float(static_cast<SNDFILE*>(file_), scratch.data(), frames);
        if (written < 0) {
            write_failed_.store(true, std::memory_order_relaxed);
            return false;
        }
        written_frames_.fetch_add(static_cast<uint64_t>(written), std::memory_order_relaxed);
    }
}

} // namespace phairdj
