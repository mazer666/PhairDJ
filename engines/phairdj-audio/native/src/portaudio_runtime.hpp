// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
// portaudio_runtime.hpp — Process-wide owner of the PortAudio library.

#pragma once

#include <portaudio.h>

#include <cstdint>
#include <mutex>
#include <string>
#include <vector>

namespace phairdj {

/**
 * Owns every call into the PortAudio library.
 *
 * PortAudio keeps global state: the initialisation flag, the host API table
 * and the list of open streams.  None of it is thread-safe.  Two threads
 * that open and close streams at the same time corrupt the global stream
 * list and crash inside Pa_CloseStream() or Pa_Terminate().
 *
 * This class is the single owner of that state.  Every call into PortAudio
 * happens under one mutex, so concurrent engines cannot race — not on
 * Pa_Initialize() / Pa_Terminate(), and not on the stream list either.
 *
 * The realtime audio callback never enters this class: the callback stays
 * lock-free and allocation-free.
 *
 * The reference count tracks the number of open output streams.  PortAudio
 * is initialised while the first stream is open and terminated again when
 * the last one is closed.
 */
class PortAudioRuntime {
public:
    /** The single process-wide instance. */
    static PortAudioRuntime& instance();

    PortAudioRuntime(const PortAudioRuntime&) = delete;
    PortAudioRuntime& operator=(const PortAudioRuntime&) = delete;

    /** The step at which an output request stopped. */
    enum class Stage {
        Ok,
        InitFailed,     ///< Pa_Initialize() failed.
        DeviceNotFound, ///< No output device matched the request.
        OpenFailed,     ///< Pa_OpenStream() failed.
        StartFailed,    ///< Pa_StartStream() failed.
    };

    /** Parameters of an output stream. */
    struct OutputRequest {
        uint32_t sample_rate{44100};
        uint32_t buffer_size{128};
        std::string device_name;  ///< Empty = system default device.
        PaStreamCallback* callback{nullptr};
        void* user_data{nullptr};
    };

    /** Result of an output request. */
    struct OutputHandle {
        PaStream* stream{nullptr};
        Stage stage{Stage::Ok};
        PaError error{paNoError};

        /** Index of the device the stream was opened on (paNoDevice if none). */
        int device_index{paNoDevice};

        bool ok() const { return stream != nullptr && stage == Stage::Ok; }
    };

    /**
     * Open and start an output stream.
     *
     * The whole sequence — initialisation, device selection, open and start
     * — runs under the PortAudio lock, so no other thread can terminate the
     * runtime in between.
     *
     * @return A handle with the stream pointer, or the failing stage.
     */
    OutputHandle open_output(const OutputRequest& request);

    /**
     * Resolve an output device name to the index of the matching device.
     *
     * An empty name resolves to the system default device.  A name selects
     * the first device whose name contains it — the same rule open_output()
     * applies.
     *
     * The query runs under the PortAudio lock.  If PortAudio is not
     * initialised yet, it is initialised for the duration of the query and
     * terminated again afterwards; that is safe because an uninitialised
     * runtime holds no open stream.
     *
     * @return The device index, or paNoDevice when no device matches.
     */
    int resolve_output_device(const std::string& device_name);

    /**
     * Stop and close a stream opened by open_output() and release the
     * reference it holds.  Closing a null stream is a no-op.
     */
    void close_output(PaStream* stream) noexcept;

    /** True while the given stream is active. */
    bool is_active(PaStream* stream) const;

    /**
     * Names of all output devices PortAudio reports.
     *
     * The query runs under the PortAudio lock, so no other thread can
     * terminate the runtime while the device list is read — the list is
     * never a half-torn one.  Devices that cannot play audio (no output
     * channel) are skipped.
     *
     * If PortAudio is not initialised yet, it is initialised for the
     * duration of the query and terminated again afterwards.  That is safe
     * because an uninitialised runtime holds no open stream.
     *
     * @return The device names in PortAudio order; empty when PortAudio
     *         cannot be initialised.
     */
    std::vector<std::string> output_device_names() const;

    /** Number of open output streams — read by the lifecycle tests. */
    unsigned refcount() const;

    /** The PortAudio error code of the last failed call. */
    PaError last_error() const;

private:
    PortAudioRuntime() = default;

    /**
     * Resolve a device name to a device index.
     *
     * The caller must hold the PortAudio lock and PortAudio must be
     * initialised.
     */
    int resolve_output_device_locked(const std::string& device_name) const;

    /** Terminate PortAudio when no stream is open any more. */
    void terminate_if_unused_locked() noexcept;

    bool initialised_{false};
    unsigned refcount_{0};
    PaError last_error_{paNoError};
    mutable std::mutex mutex_;
};

} // namespace phairdj
