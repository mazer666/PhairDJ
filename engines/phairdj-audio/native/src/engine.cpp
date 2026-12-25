// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * engine.cpp — PhairDJ audio engine: implements the C ABI from phairdj_engine.h.
 *
 * This file ties together the Decoder, Deck, Mixer, and PortAudioBackend.
 * It owns all the C++ objects and exposes only the C ABI to Rust.
 *
 * Thread model (see specs/02-audio-engine.md):
 *   - Audio callback: RT, managed by PortAudio.
 *   - Prefetch threads: one per deck, managed by Deck.
 *   - Caller thread: anything — all public C-ABI setters are atomic.
 */

#include "../include/phairdj_engine.h"

#include "bpm.hpp"
#include "deck.hpp"
#include "decoder.hpp"
#include "engine_internal.hpp"
#include "mixer.hpp"
#include "portaudio_backend.hpp"
#include "portaudio_runtime.hpp"
#include "preview.hpp"
#include "recorder.hpp"
#include "sampler.hpp"
#include "waveform.hpp"

#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstring>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

PhairdjEngine* phairdj_engine_create(const PhairdjEngineConfig* config) {
    // No device name: the system default device is used.
    return phairdj_engine_create_with_device(config, "");
}

PhairdjEngine* phairdj_engine_create_with_device(const PhairdjEngineConfig* config,
                                                  const char* output_device_name) {
    // No cue device: the cue bus stays part of the main output.
    return phairdj_engine_create_with_devices(config, output_device_name, nullptr);
}

PhairdjEngine* phairdj_engine_create_with_devices(const PhairdjEngineConfig* config,
                                                  const char* output_device_name,
                                                  const char* cue_device_name) {
    if (!config) return nullptr;

    // A null name is the same as an empty one: the system default device.
    const std::string device_name = output_device_name ? output_device_name : "";
    const std::string cue_name = cue_device_name ? cue_device_name : "";

    auto* e = new PhairdjEngine(*config);

    // Create two decks.
    for (int i = 0; i < 2; ++i) {
        e->decks[i] = std::make_unique<phairdj::Deck>();
    }

    // Create the mixer with raw deck pointers.
    std::array<phairdj::Deck*, 2> deck_ptrs = {
        e->decks[0].get(), e->decks[1].get()
    };
    e->mixer = std::make_unique<phairdj::Mixer>(deck_ptrs);
    e->mixer->configure(config->sample_rate, e->smoothing_ms);

    // Performance sampler: four sample pads that are mixed into the master
    // bus before the peak limiter.
    e->sampler = std::make_unique<phairdj::Sampler>(config->sample_rate);
    e->mixer->set_sampler(e->sampler.get());

    // Library preview: auditions a track of the library on the cue bus.  It
    // never reaches the house output.
    e->preview = std::make_unique<phairdj::PreviewPlayer>(config->sample_rate);
    e->mixer->set_preview(e->preview.get());

    // Master mix recorder: it captures the master output behind the peak
    // limiter and writes it to a WAV file.
    e->recorder = std::make_unique<phairdj::Recorder>(config->sample_rate);
    e->mixer->set_recorder(e->recorder.get());

    // Open PortAudio output.
    e->backend = std::make_unique<phairdj::PortAudioBackend>();
    const auto result = e->backend->open(
        e->mixer.get(),
        config->sample_rate,
        config->buffer_size,
        device_name);

    if (result != phairdj::BackendResult::Ok) {
        if (!device_name.empty()) {
            // The caller named a device, so the engine must play through
            // that device.  A silent engine would be a lie — the creation
            // fails instead and the caller can report the problem.
            delete e;
            return nullptr;
        }
        // Audio device unavailable (headless environment, CI, etc.).
        // Engine still works for deck control — just no sound.
        // Callers can check phairdj_engine_is_running().
        delete e->backend.release();
    }

    // Headphone cue bus (AUDIO-009): a second stream that carries the cue
    // bus of the mixer to the headphones.
    if (!cue_name.empty()) {
        const int cue_device =
            phairdj::PortAudioRuntime::instance().resolve_output_device(cue_name);
        if (cue_device == paNoDevice) {
            // The caller named a cue device that does not exist.  An engine
            // that sent the cue bus somewhere else would do the wrong thing,
            // so the creation fails.
            delete e;
            return nullptr;
        }

        const int main_device =
            e->backend ? e->backend->device_index() : paNoDevice;

        if (cue_device != main_device) {
            e->cue_backend = std::make_unique<phairdj::PortAudioCueBackend>();
            const auto cue_result = e->cue_backend->open(
                e->mixer.get(),
                config->sample_rate,
                config->buffer_size,
                cue_name);

            if (cue_result != phairdj::BackendResult::Ok) {
                // The cue device exists but cannot be opened — for example
                // because another application holds it.  The caller asked
                // for the cue bus on that device, so the creation fails.
                delete e;
                return nullptr;
            }

            // The master callback now feeds the cue ring buffer of the
            // mixer.
            if (e->backend) e->backend->set_cue_active(true);
        }
        // The cue device is the device of the main output: a second stream
        // would play the same audio twice, so the cue bus stays in the main
        // output.
    }

    return e;
}

void phairdj_engine_destroy(PhairdjEngine* engine) {
    delete engine;
}

// ---------------------------------------------------------------------------
// Output devices
// ---------------------------------------------------------------------------

uint32_t phairdj_engine_output_device_count(void) {
    const auto names = phairdj::output_device_names();
    return static_cast<uint32_t>(names.size());
}

PhairdjResult phairdj_engine_output_device_name(uint32_t index,
                                                 char*      buf,
                                                 uint32_t   buf_len) {
    if (!buf || buf_len == 0) return PhairdjResult_InvalidArg;

    const auto names = phairdj::output_device_names();
    if (index >= names.size()) return PhairdjResult_InvalidArg;

    const std::string& name = names[index];
    // The buffer must hold the name and its terminator; a smaller buffer
    // would truncate the name and make it unusable as a device selector.
    if (name.size() + 1 > buf_len) return PhairdjResult_InvalidArg;

    std::memcpy(buf, name.c_str(), name.size() + 1);
    return PhairdjResult_Ok;
}

// ---------------------------------------------------------------------------
// Track loading
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_load(PhairdjEngine*  engine,
                           uint32_t    deck_index,
                           const char* file_path) {
    if (!file_path) return PhairdjResult_InvalidArg;
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;

    const std::string path(file_path);
    const bool ok = engine->decks[deck_index]->load(path, engine->config.sample_rate);
    if (ok) {
        std::lock_guard<std::mutex> lk(engine->deck_paths_mutex);
        engine->deck_paths[deck_index] = path;
    }
    return ok ? PhairdjResult_Ok : PhairdjResult_Io;
}

PhairdjResult phairdj_engine_load_stems(PhairdjEngine* engine,
                                uint32_t   deck_index,
                                const char* path_main,
                                const char* path_v,
                                const char* path_d,
                                const char* path_b,
                                const char* path_o) {
    if (!path_main || !path_v || !path_d || !path_b || !path_o) return PhairdjResult_InvalidArg;
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;

    const std::string pm(path_main);
    const bool ok = engine->decks[deck_index]->load_stems(
        pm, std::string(path_v), std::string(path_d),
        std::string(path_b), std::string(path_o),
        engine->config.sample_rate);
    
    if (ok) {
        std::lock_guard<std::mutex> lk(engine->deck_paths_mutex);
        engine->deck_paths[deck_index] = pm;
        engine->deck_stem_paths[deck_index] = {
            std::string(path_v), std::string(path_d),
            std::string(path_b), std::string(path_o)
        };
    }
    return ok ? PhairdjResult_Ok : PhairdjResult_Io;
}

// ---------------------------------------------------------------------------
// Transport
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_play(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->play();
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_pause(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->pause();
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_seek(PhairdjEngine* engine,
                           uint32_t   deck_index,
                           uint64_t   position_frames) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->seek(position_frames);
    return PhairdjResult_Ok;
}

uint64_t phairdj_engine_position(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 0;
    return engine->decks[deck_index]->position();
}

// ---------------------------------------------------------------------------
// Mixer controls
// ---------------------------------------------------------------------------

void phairdj_engine_set_fader(PhairdjEngine* engine, uint32_t deck_index, float value) {
    if (!valid_deck(engine, deck_index)) return;
    engine->decks[deck_index]->set_gain(value);
}

void phairdj_engine_set_crossfader(PhairdjEngine* engine, float value) {
    if (!engine) return;
    engine->crossfader.store(value);
    if (engine->mixer) engine->mixer->set_crossfader(value);
}

void phairdj_engine_set_stem_gain(PhairdjEngine* engine,
                               uint32_t   deck_index,
                               uint32_t   stem_index,
                               float      value) {
    if (!valid_deck(engine, deck_index)) return;
    if (stem_index >= 4) return;
    engine->decks[deck_index]->set_stem_gain(
        static_cast<int>(stem_index), value);
}

void phairdj_engine_set_master_gain(PhairdjEngine* engine, float value) {
    if (!engine || !engine->mixer) return;
    engine->mixer->set_master_gain(value);
}

// ---------------------------------------------------------------------------
// Status queries
// ---------------------------------------------------------------------------

int phairdj_engine_is_playing(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 0;
    return engine->decks[deck_index]->is_playing() ? 1 : 0;
}

int phairdj_engine_is_loaded(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 0;
    return engine->decks[deck_index]->is_loaded() ? 1 : 0;
}

int phairdj_engine_is_running(PhairdjEngine* engine) {
    if (!engine || !engine->backend) return 0;
    return engine->backend->is_running() ? 1 : 0;
}

// ---------------------------------------------------------------------------
// BPM analysis
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_analyse_bpm(PhairdjEngine*  engine,
                                   uint32_t    deck_index,
                                   const float* samples,
                                   uint64_t     frame_count) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!samples || frame_count == 0) return PhairdjResult_InvalidArg;

    auto result = phairdj::detect_bpm(samples, frame_count,
                                    engine->config.sample_rate);
    {
        std::lock_guard<std::mutex> lk(engine->control_mutex);
        engine->beatgrids[deck_index] = std::move(result);
        engine->bpm_analysed[deck_index] = true;
    }
    return PhairdjResult_Ok;
}

float phairdj_engine_get_bpm(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 0.0f;
    std::lock_guard<std::mutex> lk(engine->control_mutex);
    // No analysis yet means no tempo: report 0.0 instead of a made-up
    // default.  An unreliable estimate is no tempo either.
    if (!engine->bpm_analysed[deck_index]) return 0.0f;
    if (!engine->beatgrids[deck_index].reliable) return 0.0f;
    const float bpm = engine->beatgrids[deck_index].bpm;
    return bpm > 0.0f ? bpm : 0.0f;
}

// ---------------------------------------------------------------------------
// Tempo control
// ---------------------------------------------------------------------------

void phairdj_engine_set_tempo_ratio(PhairdjEngine* engine,
                                 uint32_t   deck_index,
                                 float      ratio) {
    if (!valid_deck(engine, deck_index)) return;
    // Clamp to a sensible DJ range: ±50 % from original speed.
    const float clamped = std::max(0.5f, std::min(2.0f, ratio));
    engine->decks[deck_index]->set_pitch(clamped);
}

float phairdj_engine_get_tempo_ratio(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 1.0f;
    return engine->decks[deck_index]->get_pitch();
}

// ---------------------------------------------------------------------------
// Waveform analysis
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_compute_waveform(PhairdjEngine* engine,
                                       uint32_t   deck_index,
                                       uint32_t   num_bins,
                                       float*     out_min,
                                       float*     out_max) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!out_min || !out_max || num_bins == 0) return PhairdjResult_InvalidArg;

    // The path is copied under the lock.  The decode below is slow and must
    // not hold the lock, and the deck may be loaded again meanwhile.
    std::string path;
    {
        std::lock_guard<std::mutex> lk(engine->deck_paths_mutex);
        path = engine->deck_paths[deck_index];
    }
    if (path.empty()) return PhairdjResult_NotReady;

    const phairdj::WaveformStatus status = phairdj::compute_file_peaks(
        path, num_bins, engine->config.sample_rate, out_min, out_max, nullptr);

    if (status == phairdj::WaveformStatus::EmptyFile) return PhairdjResult_Internal;
    if (status != phairdj::WaveformStatus::Ok) return PhairdjResult_Io;
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_compute_stem_waveforms(PhairdjEngine* engine,
                                            uint32_t   deck_index,
                                            uint32_t   num_bins,
                                            float*     out_v,
                                            float*     out_d,
                                            float*     out_b,
                                            float*     out_o) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!out_v || !out_d || !out_b || !out_o || num_bins == 0) return PhairdjResult_InvalidArg;

    // The paths are copied under the lock: the decodes below are slow and
    // must not hold the lock, and the deck may be loaded again meanwhile.
    std::array<std::string, 4> paths;
    {
        std::lock_guard<std::mutex> lk(engine->deck_paths_mutex);
        paths = engine->deck_stem_paths[deck_index];
    }
    if (paths[0].empty()) return PhairdjResult_NotReady;

    float* outs[4] = { out_v, out_d, out_b, out_o };

    for (int s = 0; s < 4; ++s) {
        auto dec = phairdj::Decoder::open(paths[s], engine->config.sample_rate);
        if (!dec) return PhairdjResult_Io;

        const uint64_t total_frames = dec->info().total_frames;
        if (total_frames == 0) return PhairdjResult_Internal;

        for (uint32_t i = 0; i < num_bins; ++i) outs[s][i] = 0.0f;

        const double frames_per_bin =
            static_cast<double>(total_frames) / static_cast<double>(num_bins);

        constexpr uint32_t CHUNK = 4096;
        std::vector<float> buf(CHUNK * 2);
        uint64_t frames_done = 0;

        while (true) {
            uint32_t got = 0;
            const auto res = dec->read_frames(buf.data(), CHUNK, got);
            if (got == 0) break;

            for (uint32_t f = 0; f < got; ++f) {
                const uint64_t fi  = frames_done + f;
                const uint32_t bin = static_cast<uint32_t>(
                    static_cast<double>(fi) / frames_per_bin);
                if (bin >= num_bins) break;

                const float l = std::abs(buf[f * 2]);
                const float r = std::abs(buf[f * 2 + 1]);
                const float peak = (l + r) * 0.5f;

                if (peak > outs[s][bin]) outs[s][bin] = peak;
            }

            frames_done += got;
            if (res == phairdj::DecodeResult::EndOfFile) break;
            if (res != phairdj::DecodeResult::Ok) break;
        }
    }

    return PhairdjResult_Ok;
}

uint64_t phairdj_engine_total_frames(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 0;
    const auto* info = engine->decks[deck_index]->audio_info();
    return info ? info->total_frames : 0;
}

// ---------------------------------------------------------------------------
// Performance sampler  (SAMPLER-001)
//
// The sampler holds four stereo sample pads.  Loading decodes the file on
// the control thread; every other function is a plain atomic operation and
// therefore safe to call while the audio callback runs.
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_load_sample(PhairdjEngine* engine,
                                          uint32_t   slot,
                                          const char* file_path) {
    if (!file_path) return PhairdjResult_InvalidArg;
    if (!engine || !engine->sampler) return PhairdjResult_InvalidArg;
    if (slot >= static_cast<uint32_t>(phairdj::defaults::SAMPLER_SLOT_COUNT)) {
        return PhairdjResult_InvalidArg;
    }

    const bool ok = engine->sampler->load(static_cast<int>(slot),
                                           std::string(file_path));
    return ok ? PhairdjResult_Ok : PhairdjResult_Io;
}

PhairdjResult phairdj_engine_trigger_sample(PhairdjEngine* engine, uint32_t slot) {
    if (!engine || !engine->sampler) return PhairdjResult_InvalidArg;
    if (slot >= static_cast<uint32_t>(phairdj::defaults::SAMPLER_SLOT_COUNT)) {
        return PhairdjResult_InvalidArg;
    }

    // A pad without a sample cannot play.
    if (!engine->sampler->trigger(static_cast<int>(slot))) {
        return PhairdjResult_NotReady;
    }
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_stop_sample(PhairdjEngine* engine, uint32_t slot) {
    if (!engine || !engine->sampler) return PhairdjResult_InvalidArg;
    if (slot >= static_cast<uint32_t>(phairdj::defaults::SAMPLER_SLOT_COUNT)) {
        return PhairdjResult_InvalidArg;
    }
    engine->sampler->stop(static_cast<int>(slot));
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_sample_gain(PhairdjEngine* engine,
                                              uint32_t   slot,
                                              float      linear_gain) {
    if (!engine || !engine->sampler) return PhairdjResult_InvalidArg;
    if (slot >= static_cast<uint32_t>(phairdj::defaults::SAMPLER_SLOT_COUNT)) {
        return PhairdjResult_InvalidArg;
    }
    // The sampler clamps the value to 0.0 … 2.0.
    engine->sampler->set_gain(static_cast<int>(slot), linear_gain);
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_sample_loop(PhairdjEngine* engine,
                                             uint32_t   slot,
                                             int        loop_enabled) {
    if (!engine || !engine->sampler) return PhairdjResult_InvalidArg;
    if (slot >= static_cast<uint32_t>(phairdj::defaults::SAMPLER_SLOT_COUNT)) {
        return PhairdjResult_InvalidArg;
    }
    engine->sampler->set_loop(static_cast<int>(slot), loop_enabled != 0);
    return PhairdjResult_Ok;
}

int phairdj_engine_is_sample_playing(PhairdjEngine* engine, uint32_t slot) {
    if (!engine || !engine->sampler) return 0;
    if (slot >= static_cast<uint32_t>(phairdj::defaults::SAMPLER_SLOT_COUNT)) {
        return 0;
    }
    return engine->sampler->is_playing(static_cast<int>(slot)) ? 1 : 0;
}

// ---------------------------------------------------------------------------
// Library preview
//
// The preview auditions a track of the library on the cue bus.  The decoding
// happens on the calling thread; the audio callback picks the result up
// without a lock and mixes it into the cue bus only.
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_start_preview(PhairdjEngine* engine,
                                            const char*   utf8_path) {
    if (!engine || !engine->preview) return PhairdjResult_InvalidArg;
    if (!utf8_path) return PhairdjResult_InvalidArg;

    const bool ok = engine->preview->start(std::string(utf8_path));
    return ok ? PhairdjResult_Ok : PhairdjResult_Io;
}

void phairdj_engine_stop_preview(PhairdjEngine* engine) {
    if (!engine || !engine->preview) return;
    engine->preview->stop();
}

int phairdj_engine_is_previewing(const PhairdjEngine* engine) {
    if (!engine || !engine->preview) return 0;
    return engine->preview->is_previewing() ? 1 : 0;
}
