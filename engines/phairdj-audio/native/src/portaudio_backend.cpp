// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
// portaudio_backend.cpp — PortAudio output backend implementation.

#include "portaudio_backend.hpp"

#include "portaudio_runtime.hpp"

#include <cstring>

namespace phairdj {

std::vector<std::string> output_device_names() {
    return PortAudioRuntime::instance().output_device_names();
}

PortAudioBackend::PortAudioBackend() = default;

PortAudioBackend::~PortAudioBackend() {
    close();
}

// ---------------------------------------------------------------------------
// open
// ---------------------------------------------------------------------------

BackendResult PortAudioBackend::open(Mixer*              mixer,
                                      uint32_t            sample_rate,
                                      uint32_t            buffer_size,
                                      const std::string&  device_name) {
    mixer_ = mixer;

    // The runtime owns every call into PortAudio and serialises them, so
    // several engines can open and close streams at the same time.
    PortAudioRuntime::OutputRequest request;
    request.sample_rate = sample_rate;
    request.buffer_size = buffer_size;
    request.device_name = device_name;
    request.callback    = &PortAudioBackend::pa_callback;
    request.user_data   = this;

    const auto handle = PortAudioRuntime::instance().open_output(request);
    if (!handle.ok()) {
        last_pa_error_ = handle.error;
        switch (handle.stage) {
            case PortAudioRuntime::Stage::InitFailed:
                return BackendResult::PaInitError;
            case PortAudioRuntime::Stage::DeviceNotFound:
                return BackendResult::DeviceNotFound;
            case PortAudioRuntime::Stage::OpenFailed:
                return BackendResult::StreamOpenError;
            case PortAudioRuntime::Stage::StartFailed:
                return BackendResult::StreamStartError;
            case PortAudioRuntime::Stage::Ok:
                break;
        }
        return BackendResult::StreamOpenError;
    }

    stream_ = handle.stream;
    device_index_ = handle.device_index;
    return BackendResult::Ok;
}

// ---------------------------------------------------------------------------
// close
// ---------------------------------------------------------------------------

void PortAudioBackend::close() {
    if (!stream_) return;

    PortAudioRuntime::instance().close_output(stream_);
    stream_ = nullptr;
}

bool PortAudioBackend::is_running() const {
    return PortAudioRuntime::instance().is_active(stream_);
}

std::string PortAudioBackend::last_error() const {
    return Pa_GetErrorText(last_pa_error_);
}

// ---------------------------------------------------------------------------
// Audio callback
// ---------------------------------------------------------------------------

int PortAudioBackend::pa_callback(const void* /*input*/,
                                   void*        output,
                                   unsigned long frames_per_buffer,
                                   const PaStreamCallbackTimeInfo* /*time*/,
                                   PaStreamCallbackFlags /*flags*/,
                                   void* user_data) {
    auto* self = static_cast<PortAudioBackend*>(user_data);
    return self->on_callback(static_cast<float*>(output),
                              static_cast<uint32_t>(frames_per_buffer));
}

int PortAudioBackend::on_callback(float* output, uint32_t frames) noexcept {
    // Clear buffer first (silence if mixer has nothing).
    std::memset(output, 0, static_cast<std::size_t>(frames) * 2 * sizeof(float));

    if (mixer_) {
        mixer_->process_block(output, frames);

        // The cue stream consumes the cue bus of this render.  The push is
        // lock-free and allocation-free; a full ring buffer drops the frames
        // instead of stalling the master output.
        if (cue_active_.load(std::memory_order_relaxed)) {
            mixer_->push_cue_block(frames);
        }
    }

    // paContinue keeps the stream running.
    return paContinue;
}

// ---------------------------------------------------------------------------
// PortAudioCueBackend  (AUDIO-009, second output stream)
// ---------------------------------------------------------------------------

PortAudioCueBackend::PortAudioCueBackend() = default;

PortAudioCueBackend::~PortAudioCueBackend() {
    close();
}

BackendResult PortAudioCueBackend::open(Mixer*              mixer,
                                        uint32_t            sample_rate,
                                        uint32_t            buffer_size,
                                        const std::string&  device_name) {
    mixer_ = mixer;

    PortAudioRuntime::OutputRequest request;
    request.sample_rate = sample_rate;
    request.buffer_size = buffer_size;
    request.device_name = device_name;
    request.callback    = &PortAudioCueBackend::pa_callback;
    request.user_data   = this;

    const auto handle = PortAudioRuntime::instance().open_output(request);
    if (!handle.ok()) {
        last_pa_error_ = handle.error;
        switch (handle.stage) {
            case PortAudioRuntime::Stage::InitFailed:
                return BackendResult::PaInitError;
            case PortAudioRuntime::Stage::DeviceNotFound:
                return BackendResult::DeviceNotFound;
            case PortAudioRuntime::Stage::OpenFailed:
                return BackendResult::StreamOpenError;
            case PortAudioRuntime::Stage::StartFailed:
                return BackendResult::StreamStartError;
            case PortAudioRuntime::Stage::Ok:
                break;
        }
        return BackendResult::StreamOpenError;
    }

    stream_ = handle.stream;
    return BackendResult::Ok;
}

void PortAudioCueBackend::close() {
    if (!stream_) return;

    PortAudioRuntime::instance().close_output(stream_);
    stream_ = nullptr;
}

bool PortAudioCueBackend::is_running() const {
    return PortAudioRuntime::instance().is_active(stream_);
}

std::string PortAudioCueBackend::last_error() const {
    return Pa_GetErrorText(last_pa_error_);
}

int PortAudioCueBackend::pa_callback(const void* /*input*/,
                                      void*        output,
                                      unsigned long frames_per_buffer,
                                      const PaStreamCallbackTimeInfo* /*time*/,
                                      PaStreamCallbackFlags /*flags*/,
                                      void* user_data) {
    auto* self = static_cast<PortAudioCueBackend*>(user_data);
    return self->on_callback(static_cast<float*>(output),
                              static_cast<uint32_t>(frames_per_buffer));
}

int PortAudioCueBackend::on_callback(float* output, uint32_t frames) noexcept {
    if (mixer_) {
        // The pop writes the frames the ring buffer holds and silences the
        // rest — no allocation, no lock, no I/O on the realtime thread.
        mixer_->pop_cue_block(output, frames);
    } else {
        std::memset(output, 0, static_cast<std::size_t>(frames) * 2 * sizeof(float));
    }

    // paContinue keeps the stream running.
    return paContinue;
}

} // namespace phairdj
