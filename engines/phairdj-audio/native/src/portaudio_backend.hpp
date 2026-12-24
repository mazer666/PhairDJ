// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * portaudio_backend.hpp — PortAudio output device backend.
 *
 * Opens the audio device, registers the realtime callback, and drives the
 * Mixer.  Used on Linux and Windows.  The macOS CoreAudio backend (Phase 2)
 * will implement the same interface via a platform #ifdef in engine.cpp.
 */

#pragma once

#include "mixer.hpp"

#include <portaudio.h>
#include <string>
#include <vector>

namespace phairdj {

/**
 * Names of the output devices the audio backend can play through.
 *
 * Only devices that can play audio (at least one output channel) are
 * listed.  The names are the ones the backend matches a requested device
 * name against.
 *
 * The list is empty when no audio backend is available — for example on a
 * machine without an audio device.
 */
std::vector<std::string> output_device_names();

/**
 * Result of backend initialisation.
 */
enum class BackendResult {
    Ok,
    PaInitError,      ///< Pa_Initialize() failed.
    DeviceNotFound,   ///< Requested device name not found.
    StreamOpenError,  ///< Pa_OpenStream() failed.
    StreamStartError, ///< Pa_StartStream() failed.
};

/**
 * PortAudio output backend.
 *
 * Lifecycle: construct → open() → (stream runs) → close() → destruct.
 *
 * The global PortAudio lifecycle is not owned by this class: it holds one
 * reference in PortAudioRuntime for its lifetime, so several backends can
 * exist at the same time without racing on Pa_Initialize() / Pa_Terminate().
 */
class PortAudioBackend {
public:
    PortAudioBackend();
    ~PortAudioBackend();

    // Non-copyable.
    PortAudioBackend(const PortAudioBackend&) = delete;
    PortAudioBackend& operator=(const PortAudioBackend&) = delete;

    /**
     * Open the output device and start the audio stream.
     *
     * @param mixer        The mixer to call each callback.
     * @param sample_rate  Output sample rate (e.g. 44100).
     * @param buffer_size  Frames per callback (e.g. 128).
     * @param device_name  Empty string = system default.
     */
    BackendResult open(Mixer*       mixer,
                       uint32_t     sample_rate,
                       uint32_t     buffer_size,
                       const std::string& device_name);

    /** Stop the stream and release the device. */
    void close();

    /** True while the stream is running. */
    bool is_running() const;

    /** Human-readable description of the last PortAudio error. */
    std::string last_error() const;

private:
    /** Static callback forwarded to the instance method below. */
    static int pa_callback(const void* input, void* output,
                            unsigned long frames_per_buffer,
                            const PaStreamCallbackTimeInfo* time_info,
                            PaStreamCallbackFlags status_flags,
                            void* user_data);

    /** Instance callback — called by PortAudio on the RT thread. */
    int on_callback(float* output, uint32_t frames) noexcept;

    PaStream* stream_{nullptr};
    Mixer*    mixer_{nullptr};
    PaError   last_pa_error_{paNoError};
};

} // namespace phairdj
