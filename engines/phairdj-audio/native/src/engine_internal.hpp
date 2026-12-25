// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * engine_internal.hpp — Layout of the opaque engine handle.
 *
 * The handle is private to the engine implementation; the public contract is
 * the C ABI declared in `include/phairdj_engine.h`.  The struct lives in its
 * own header so the C ABI can be split over several translation units
 * without duplicating the definition.
 */

#pragma once

#include "../include/phairdj_engine.h"

#include "bpm.hpp"
#include "deck.hpp"
#include "decoder.hpp"
#include "mixer.hpp"
#include "portaudio_backend.hpp"
#include "preview.hpp"
#include "recorder.hpp"
#include "sampler.hpp"

#include <array>
#include <atomic>
#include <memory>
#include <mutex>
#include <string>

// ---------------------------------------------------------------------------
// PhairdjEngine struct — the opaque handle returned to callers
// ---------------------------------------------------------------------------

struct PhairdjEngine {
    PhairdjEngineConfig config;

    // Two decks.
    std::array<std::unique_ptr<phairdj::Deck>, 2> decks;

    // Mixer that sums the decks.
    std::unique_ptr<phairdj::Mixer> mixer;

    // Performance sampler with four sample pads (SAMPLER-001).
    std::unique_ptr<phairdj::Sampler> sampler;

    // Library preview player: auditions a track of the library on the cue
    // bus.  It is mixed into the cue bus and into nothing else.
    std::unique_ptr<phairdj::PreviewPlayer> preview;

    // Master mix recorder: captures the master output into a WAV file.
    //
    // The member is declared before the audio backends on purpose: the
    // members are destroyed in reverse order, so the backend stops the
    // audio callback before the recorder goes away.  A callback that
    // pushed into a destroyed recorder would be a use-after-free.
    std::unique_ptr<phairdj::Recorder> recorder;

    // Audio output backend.
    std::unique_ptr<phairdj::PortAudioBackend> backend;

    // Second output backend for the headphone cue bus (AUDIO-009).
    // Empty when the cue bus plays through the device of the main output.
    std::unique_ptr<phairdj::PortAudioCueBackend> cue_backend;

    // BPM result per deck (set after analysis; read by the UI).
    std::array<phairdj::BeatgridResult, 2> beatgrids;

    // True once an analysis ran for the deck.  Without it there is no
    // tempo to report — the engine never invents one.
    std::array<bool, 2> bpm_analysed{false, false};

    // File path last loaded per deck — used for waveform peak computation.
    std::array<std::string, 2> deck_paths;

    // Stem paths last loaded per deck. Empty if stems not loaded.
    std::array<std::array<std::string, 4>, 2> deck_stem_paths;

    // Mutex that guards deck_paths and deck_stem_paths.
    //
    // It is a control mutex: it is taken by the thread that loads a deck and
    // by the thread that asks for peaks, never by the audio callback.  The
    // paths are therefore free of data races without ever putting a lock
    // into the realtime path.
    std::mutex deck_paths_mutex;

    // Mutex protects beatgrids and non-RT control operations.
    std::mutex control_mutex;

    // Per-deck crossfader position (exposed via setter).
    std::atomic<float> crossfader{0.5f};

    // The curve the crossfader follows (MIXER-003).
    std::atomic<PhairdjCrossfaderCurve> crossfader_curve{
        PhairdjCrossfaderCurve_ConstantPower};

    // Ramp time of every continuous parameter (MIXER-006).
    double smoothing_ms{phairdj::defaults::SMOOTHING_MS};

    explicit PhairdjEngine(const PhairdjEngineConfig& cfg) : config(cfg), beatgrids{} {}

    /**
     * Release the engine.
     *
     * The audio streams are closed first: the callback must not run while
     * the mixer is changed.  Then the recorder is detached from the mixer,
     * so that the mixer can never reach a recorder that is gone.
     */
    ~PhairdjEngine() {
        if (backend) backend->close();
        if (cue_backend) cue_backend->close();
        if (mixer) mixer->set_recorder(nullptr);
    }
};

/** True when the engine handle and the deck index are valid. */
inline bool valid_deck(const PhairdjEngine* e, uint32_t idx) {
    return e != nullptr && idx < 2;
}
