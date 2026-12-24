// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
// portaudio_runtime.cpp — Process-wide owner of the PortAudio library.

#include "portaudio_runtime.hpp"

namespace phairdj {

PortAudioRuntime& PortAudioRuntime::instance() {
    // Function-local static: initialised once, thread-safe by the standard.
    static PortAudioRuntime runtime;
    return runtime;
}

PortAudioRuntime::OutputHandle PortAudioRuntime::open_output(
    const OutputRequest& request) {
    std::lock_guard<std::mutex> lock(mutex_);

    OutputHandle handle;

    if (!initialised_) {
        const PaError err = Pa_Initialize();
        if (err != paNoError) {
            last_error_ = err;
            handle.stage = Stage::InitFailed;
            handle.error = err;
            return handle;
        }
        initialised_ = true;
    }

    // Resolve the output device.
    const PaDeviceIndex device_idx = resolve_output_device_locked(request.device_name);
    if (device_idx == paNoDevice) {
        last_error_ = paDeviceUnavailable;
        handle.stage = Stage::DeviceNotFound;
        handle.error = paDeviceUnavailable;
        terminate_if_unused_locked();
        return handle;
    }
    handle.device_index = device_idx;

    const PaDeviceInfo* device_info = Pa_GetDeviceInfo(device_idx);
    if (!device_info) {
        last_error_ = paDeviceUnavailable;
        handle.stage = Stage::DeviceNotFound;
        handle.error = paDeviceUnavailable;
        terminate_if_unused_locked();
        return handle;
    }

    PaStreamParameters out_params{};
    out_params.device                    = device_idx;
    out_params.channelCount              = 2;
    out_params.sampleFormat              = paFloat32;
    out_params.suggestedLatency          = device_info->defaultLowOutputLatency;
    out_params.hostApiSpecificStreamInfo = nullptr;

    PaError err = Pa_OpenStream(
        &handle.stream,
        nullptr,              // no input
        &out_params,
        static_cast<double>(request.sample_rate),
        static_cast<unsigned long>(request.buffer_size),
        paClipOff,            // we handle limiting ourselves
        request.callback,
        request.user_data);

    if (err != paNoError) {
        last_error_ = err;
        handle.stage = Stage::OpenFailed;
        handle.error = err;
        handle.stream = nullptr;
        terminate_if_unused_locked();
        return handle;
    }

    err = Pa_StartStream(handle.stream);
    if (err != paNoError) {
        last_error_ = err;
        handle.stage = Stage::StartFailed;
        handle.error = err;
        Pa_CloseStream(handle.stream);
        handle.stream = nullptr;
        terminate_if_unused_locked();
        return handle;
    }

    ++refcount_;
    return handle;
}

void PortAudioRuntime::close_output(PaStream* stream) noexcept {
    std::lock_guard<std::mutex> lock(mutex_);

    if (!stream) return;

    Pa_StopStream(stream);
    Pa_CloseStream(stream);

    if (refcount_ > 0) --refcount_;
    terminate_if_unused_locked();
}

bool PortAudioRuntime::is_active(PaStream* stream) const {
    std::lock_guard<std::mutex> lock(mutex_);
    return stream != nullptr && Pa_IsStreamActive(stream) == 1;
}

std::vector<std::string> PortAudioRuntime::output_device_names() const {
    std::lock_guard<std::mutex> lock(mutex_);

    std::vector<std::string> names;

    // An initialised runtime holds at least one open stream, so it must
    // not be terminated while the device list is read.  An uninitialised
    // runtime holds none: PortAudio can be started for the query and
    // stopped again right afterwards.
    const bool was_initialised = initialised_;
    if (!was_initialised) {
        if (Pa_Initialize() != paNoError) {
            return names;
        }
    }

    const int count = Pa_GetDeviceCount();
    if (count > 0) {
        names.reserve(static_cast<std::size_t>(count));
        for (int i = 0; i < count; ++i) {
            const PaDeviceInfo* info = Pa_GetDeviceInfo(i);
            if (!info) continue;
            // Only devices that can play audio are useful as an output.
            if (info->maxOutputChannels <= 0) continue;
            names.emplace_back(info->name);
        }
    }

    if (!was_initialised) {
        Pa_Terminate();
    }

    return names;
}

unsigned PortAudioRuntime::refcount() const {
    std::lock_guard<std::mutex> lock(mutex_);
    return refcount_;
}

PaError PortAudioRuntime::last_error() const {
    std::lock_guard<std::mutex> lock(mutex_);
    return last_error_;
}

int PortAudioRuntime::resolve_output_device(const std::string& device_name) {
    std::lock_guard<std::mutex> lock(mutex_);

    // An initialised runtime holds at least one open stream, so it must not
    // be terminated while the device is resolved.  An uninitialised runtime
    // holds none: PortAudio can be started for the query and stopped again
    // right afterwards.
    const bool was_initialised = initialised_;
    if (!was_initialised) {
        if (Pa_Initialize() != paNoError) {
            last_error_ = paDeviceUnavailable;
            return paNoDevice;
        }
    }

    const int index = resolve_output_device_locked(device_name);
    if (index == paNoDevice) {
        last_error_ = paDeviceUnavailable;
    }

    if (!was_initialised) {
        Pa_Terminate();
    }

    return index;
}

int PortAudioRuntime::resolve_output_device_locked(const std::string& device_name) const {
    const PaDeviceIndex default_device = Pa_GetDefaultOutputDevice();
    if (default_device == paNoDevice) return paNoDevice;

    if (device_name.empty()) return default_device;

    const int count = Pa_GetDeviceCount();
    for (int i = 0; i < count; ++i) {
        const PaDeviceInfo* info = Pa_GetDeviceInfo(i);
        if (info &&
            std::string(info->name).find(device_name) != std::string::npos &&
            info->maxOutputChannels >= 2) {
            return i;
        }
    }
    return paNoDevice;
}

void PortAudioRuntime::terminate_if_unused_locked() noexcept {
    if (refcount_ == 0 && initialised_) {
        Pa_Terminate();
        initialised_ = false;
    }
}

} // namespace phairdj
