// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * engine_dsp.cpp — C ABI of the mixer chain: equaliser, filter, smoothing,
 * panic mute, level meters, cue points, loop region and offline rendering.
 *
 * The functions live in their own translation unit so that engine.cpp stays
 * readable.  Every setter is a plain atomic store and therefore safe to call
 * from the control thread while the audio callback is running.
 *
 * The offline file analysis lives in engine_analysis.cpp; it needs no engine
 * instance and decodes the file on its own.
 */

#include "../include/phairdj_engine.h"

#include "engine_defaults.hpp"
#include "engine_internal.hpp"

#include <algorithm>
#include <string>

namespace {

/** True when the band index addresses one of the three equaliser bands. */
bool valid_band(uint32_t band) {
    return band < static_cast<uint32_t>(phairdj::EQ_BAND_COUNT);
}

/** True when the cue slot addresses one of the eight cue slots. */
bool valid_slot(uint32_t slot) {
    return slot < static_cast<uint32_t>(phairdj::defaults::CUE_SLOT_COUNT);
}

/** True when the value is one of the three crossfader curves (MIXER-003). */
bool valid_crossfader_curve(PhairdjCrossfaderCurve curve) {
    return curve == PhairdjCrossfaderCurve_ConstantPower ||
           curve == PhairdjCrossfaderCurve_Linear ||
           curve == PhairdjCrossfaderCurve_ScratchCut;
}

/**
 * Wake the prefetch thread of every deck that plays.
 *
 * The offline render consumes the ring buffer of a deck much faster than the
 * real time, so the producer has to refill it while the render runs.  The
 * wakeup is a control thread operation — the realtime callback never calls
 * it, because it takes a mutex.
 */
void wake_decks_for_offline_render(PhairdjEngine* engine) {
    if (!engine) return;
    for (const auto& deck : engine->decks) {
        if (!deck) continue;
        if (!deck->is_loaded()) continue;
        deck->wake_prefetch();
    }
}

} // namespace

// ---------------------------------------------------------------------------
// Equaliser, filter and smoothing
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_set_eq(PhairdjEngine* engine,
                                     uint32_t   deck_index,
                                     uint32_t   band,
                                     float      linear_gain) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!valid_band(band)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_eq_gain(static_cast<int>(band), linear_gain);
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_eq_db(PhairdjEngine* engine,
                                        uint32_t   deck_index,
                                        uint32_t   band,
                                        float      db) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!valid_band(band)) return PhairdjResult_InvalidArg;

    // The documented range is -40 dB ... +10 dB; the end positions are
    // reachable and exact.
    const double clamped = std::clamp(static_cast<double>(db),
                                      phairdj::defaults::EQ_MIN_DB,
                                      phairdj::defaults::EQ_MAX_DB);
    engine->decks[deck_index]->set_eq_gain(
        static_cast<int>(band),
        static_cast<float>(phairdj::db_to_linear(clamped)));
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_eq_kill(PhairdjEngine* engine,
                                          uint32_t   deck_index,
                                          uint32_t   band,
                                          int        kill) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!valid_band(band)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_eq_kill(static_cast<int>(band), kill != 0);
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_filter(PhairdjEngine* engine,
                                         uint32_t   deck_index,
                                         float      bipolar_value) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_filter(bipolar_value);
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_filter_resonance(PhairdjEngine* engine,
                                                   uint32_t   deck_index,
                                                   float      q) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_filter_resonance(static_cast<double>(q));
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_smoothing_ms(PhairdjEngine* engine, float ms) {
    if (!engine) return PhairdjResult_InvalidArg;
    const double clamped = std::clamp(static_cast<double>(ms),
                                      phairdj::defaults::SMOOTHING_MIN_MS,
                                      phairdj::defaults::SMOOTHING_MAX_MS);
    engine->smoothing_ms = clamped;
    for (auto& deck : engine->decks) {
        if (deck) deck->set_smoothing_ms(clamped);
    }
    if (engine->mixer) engine->mixer->set_smoothing_ms(clamped);
    return PhairdjResult_Ok;
}

// ---------------------------------------------------------------------------
// Channel trim
// ---------------------------------------------------------------------------

void phairdj_engine_set_trim(PhairdjEngine* engine, uint32_t deck_index, float linear_gain) {
    if (!valid_deck(engine, deck_index)) return;
    // The deck clamps the value to the accepted range and ramps the change,
    // so a click-free transition is guaranteed.
    engine->decks[deck_index]->set_trim(linear_gain);
}

float phairdj_engine_get_trim(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return phairdj::defaults::TRIM_DEFAULT;
    return engine->decks[deck_index]->trim();
}

// ---------------------------------------------------------------------------
// Crossfader curve (MIXER-003)
// ---------------------------------------------------------------------------

void phairdj_engine_set_crossfader_curve(PhairdjEngine* engine, PhairdjCrossfaderCurve curve) {
    if (!engine) return;
    // An unknown value is ignored: the mixer only knows the three curves, so
    // the curve that is in place stays in place.
    if (!valid_crossfader_curve(curve)) return;
    engine->crossfader_curve.store(curve, std::memory_order_relaxed);
    if (engine->mixer) engine->mixer->set_crossfader_curve(curve);
}

PhairdjCrossfaderCurve phairdj_engine_get_crossfader_curve(PhairdjEngine* engine) {
    if (!engine) return PhairdjCrossfaderCurve_ConstantPower;
    return engine->crossfader_curve.load(std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Key lock / master tempo  (DECK-006)
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_set_key_lock(PhairdjEngine* engine,
                                           uint32_t   deck_index,
                                           int        enabled) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_key_lock(enabled != 0);
    return PhairdjResult_Ok;
}

int phairdj_engine_is_key_lock(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 0;
    return engine->decks[deck_index]->is_key_lock() ? 1 : 0;
}

// ---------------------------------------------------------------------------
// DJ effects: stereo echo and Schroeder reverb
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_set_fx_echo(PhairdjEngine* engine,
                                          uint32_t   deck_index,
                                          float      wet,
                                          float      feedback,
                                          float      delay_ms) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_fx_echo(wet, feedback, delay_ms);
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_fx_reverb(PhairdjEngine* engine,
                                            uint32_t   deck_index,
                                            float      wet,
                                            float      decay) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_fx_reverb(wet, decay);
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_fx_flanger(PhairdjEngine* engine,
                                             uint32_t   deck_index,
                                             float      wet,
                                             float      rate_hz,
                                             float      depth,
                                             float      feedback) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_fx_flanger(wet, rate_hz, depth, feedback);
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_set_fx_phaser(PhairdjEngine* engine,
                                            uint32_t   deck_index,
                                            float      wet,
                                            float      rate_hz,
                                            float      depth,
                                            float      feedback) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->set_fx_phaser(wet, rate_hz, depth, feedback);
    return PhairdjResult_Ok;
}

// ---------------------------------------------------------------------------
// Panic mute
// ---------------------------------------------------------------------------

void phairdj_engine_set_panic_mute(PhairdjEngine* engine, int muted) {
    if (!engine || !engine->mixer) return;
    engine->mixer->set_panic_mute(muted != 0);
}

int phairdj_engine_is_panic_muted(PhairdjEngine* engine) {
    if (!engine || !engine->mixer) return 0;
    return engine->mixer->is_panic_muted() ? 1 : 0;
}

// ---------------------------------------------------------------------------
// Level meters
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_get_deck_levels(PhairdjEngine* engine,
                                              uint32_t   deck_index,
                                              float*     left,
                                              float*     right) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!left || !right) return PhairdjResult_InvalidArg;
    *left  = engine->decks[deck_index]->peak_left();
    *right = engine->decks[deck_index]->peak_right();
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_get_master_levels(PhairdjEngine* engine,
                                                float*     left,
                                                float*     right) {
    if (!engine || !engine->mixer) return PhairdjResult_InvalidArg;
    if (!left || !right) return PhairdjResult_InvalidArg;
    *left  = engine->mixer->master_peak_left();
    *right = engine->mixer->master_peak_right();
    return PhairdjResult_Ok;
}

// ---------------------------------------------------------------------------
// Cue points
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_set_cue(PhairdjEngine* engine,
                                      uint32_t   deck_index,
                                      uint32_t   slot,
                                      uint64_t   frame) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!valid_slot(slot)) return PhairdjResult_InvalidArg;
    if (!engine->decks[deck_index]->set_cue(static_cast<int>(slot), frame)) {
        return PhairdjResult_InvalidArg;
    }
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_clear_cue(PhairdjEngine* engine,
                                        uint32_t   deck_index,
                                        uint32_t   slot) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!valid_slot(slot)) return PhairdjResult_InvalidArg;
    if (!engine->decks[deck_index]->clear_cue(static_cast<int>(slot))) {
        return PhairdjResult_InvalidArg;
    }
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_jump_to_cue(PhairdjEngine* engine,
                                          uint32_t   deck_index,
                                          uint32_t   slot) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    if (!valid_slot(slot)) return PhairdjResult_InvalidArg;
    if (!engine->decks[deck_index]->has_cue(static_cast<int>(slot))) {
        return PhairdjResult_NotReady;
    }
    if (!engine->decks[deck_index]->jump_to_cue(static_cast<int>(slot))) {
        return PhairdjResult_NotReady;
    }
    return PhairdjResult_Ok;
}

// ---------------------------------------------------------------------------
// Loop region
// ---------------------------------------------------------------------------

PhairdjResult phairdj_engine_set_loop(PhairdjEngine* engine,
                                       uint32_t   deck_index,
                                       uint64_t   start_frame,
                                       uint64_t   end_frame,
                                       int        enabled) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    // A loop of zero (or negative) length is refused by name.
    if (end_frame <= start_frame) return PhairdjResult_InvalidArg;

    if (!engine->decks[deck_index]->set_loop(start_frame, end_frame, enabled != 0)) {
        return PhairdjResult_InvalidArg;
    }
    return PhairdjResult_Ok;
}

PhairdjResult phairdj_engine_clear_loop(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return PhairdjResult_InvalidArg;
    engine->decks[deck_index]->clear_loop();
    return PhairdjResult_Ok;
}

bool phairdj_engine_get_loop(PhairdjEngine* engine,
                             uint32_t   deck_index,
                             uint64_t*  out_start,
                             uint64_t*  out_end) {
    if (!valid_deck(engine, deck_index)) return false;
    if (!out_start || !out_end) return false;

    // The deck holds the region in three atomics; the read needs no lock,
    // so it is safe to call from the audio thread as well.
    if (!engine->decks[deck_index]->loop_enabled()) return false;

    *out_start = engine->decks[deck_index]->loop_start();
    *out_end   = engine->decks[deck_index]->loop_end();
    return true;
}

// ---------------------------------------------------------------------------
// Slip mode  (slip loop and beat-roll)
// ---------------------------------------------------------------------------

void phairdj_engine_set_slip(PhairdjEngine* engine, uint32_t deck_index, bool enabled) {
    if (!valid_deck(engine, deck_index)) return;
    engine->decks[deck_index]->set_slip(enabled);
}

bool phairdj_engine_get_slip(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return false;
    return engine->decks[deck_index]->slip_enabled();
}

uint64_t phairdj_engine_get_slip_frame(PhairdjEngine* engine, uint32_t deck_index) {
    if (!valid_deck(engine, deck_index)) return 0;
    return engine->decks[deck_index]->slip_frame();
}

// ---------------------------------------------------------------------------
// Cue bus  (AUDIO-009)
// ---------------------------------------------------------------------------

void phairdj_engine_set_deck_cue(PhairdjEngine* engine, uint32_t deck_index, int enabled) {
    if (!engine || !engine->mixer) return;
    if (deck_index >= 2) return;
    engine->mixer->set_deck_cue(static_cast<int>(deck_index), enabled != 0);
}

int phairdj_engine_is_deck_cue(PhairdjEngine* engine, uint32_t deck_index) {
    if (!engine || !engine->mixer) return 0;
    if (deck_index >= 2) return 0;
    return engine->mixer->is_deck_cue(static_cast<int>(deck_index)) ? 1 : 0;
}

void phairdj_engine_set_cue_mix(PhairdjEngine* engine, float value) {
    if (!engine || !engine->mixer) return;
    engine->mixer->set_cue_mix(value);
}

void phairdj_engine_set_cue_gain(PhairdjEngine* engine, float value) {
    if (!engine || !engine->mixer) return;
    engine->mixer->set_cue_gain(value);
}

void phairdj_engine_set_cue_split(PhairdjEngine* engine, int enabled) {
    if (!engine || !engine->mixer) return;
    engine->mixer->set_cue_split(enabled != 0);
}

int phairdj_engine_is_cue_split(const PhairdjEngine* engine) {
    if (!engine || !engine->mixer) return 0;
    return engine->mixer->is_cue_split() ? 1 : 0;
}

PhairdjResult phairdj_engine_render_cue_block(PhairdjEngine* engine,
                                          float*     interleaved_out,
                                          uint32_t   num_frames) {
    if (!engine || !engine->mixer) return PhairdjResult_InvalidArg;
    if (!interleaved_out || num_frames == 0) return PhairdjResult_InvalidArg;
    if (num_frames > phairdj::defaults::MAX_BLOCK_FRAMES) return PhairdjResult_InvalidArg;

    // The render is a control thread operation: the decks are told to
    // refill their buffers before the block is rendered.
    wake_decks_for_offline_render(engine);

    // The mixer renders the master signal and the cue bus in one pass, so
    // the cue bus reflects the real engine state.  The offline render owns
    // the engine while it runs, so no realtime callback renders at the same
    // time.
    engine->mixer->process_cue_block_offline(interleaved_out, num_frames);
    return PhairdjResult_Ok;
}

int phairdj_engine_has_cue_output(PhairdjEngine* engine) {
    // The cue bus plays through a second stream only when a cue device was
    // requested and it differs from the device of the main output.
    if (!engine || !engine->cue_backend) return 0;
    return engine->cue_backend->is_running() ? 1 : 0;
}

// ---------------------------------------------------------------------------
// Diagnostics and offline rendering
// ---------------------------------------------------------------------------

uint64_t phairdj_engine_underrun_count(PhairdjEngine* engine) {
    if (!engine) return 0;
    uint64_t total = 0;
    for (const auto& deck : engine->decks) {
        if (deck) total += deck->underrun_count();
    }
    return total;
}

PhairdjResult phairdj_engine_render_block(PhairdjEngine* engine,
                                          float*     interleaved_out,
                                          uint32_t   num_frames) {
    if (!engine || !engine->mixer) return PhairdjResult_InvalidArg;
    if (!interleaved_out || num_frames == 0) return PhairdjResult_InvalidArg;
    if (num_frames > phairdj::defaults::MAX_BLOCK_FRAMES) return PhairdjResult_InvalidArg;

    // The render is a control thread operation: the decks are told to
    // refill their buffers before the block is rendered.
    wake_decks_for_offline_render(engine);

    // The renderer uses the same chain as the realtime callback, so the
    // result reflects the real engine state.  The offline render owns the
    // engine while it runs, so no realtime callback renders at the same
    // time and the render is deterministic.
    engine->mixer->process_block_offline(interleaved_out, num_frames);
    return PhairdjResult_Ok;
}

// ---------------------------------------------------------------------------
// Master mix recording
//
// The recorder captures the master output behind the peak limiter.  The
// audio callback only copies into a pre-allocated ring buffer; a writer
// thread writes the WAV file.  The start and the stop of a recording are
// control-thread operations.
// ---------------------------------------------------------------------------

int32_t phairdj_engine_start_recording(PhairdjEngine* engine, const char* path_utf8) {
    if (!engine || !path_utf8 || !engine->recorder) return PhairdjResult_InvalidArg;

    switch (engine->recorder->start(std::string(path_utf8))) {
        case phairdj::RecorderError::None:
            return PhairdjResult_Ok;
        case phairdj::RecorderError::AlreadyRecording:
            return PhairdjResult_NotReady;
        case phairdj::RecorderError::IoError:
            return PhairdjResult_Io;
        case phairdj::RecorderError::Internal:
        default:
            return PhairdjResult_Internal;
    }
}

int32_t phairdj_engine_stop_recording(PhairdjEngine* engine,
                                       uint64_t* out_frames_written,
                                       uint64_t* out_dropped_frames) {
    if (!engine || !engine->recorder) return PhairdjResult_InvalidArg;

    uint64_t frames_written = 0;
    uint64_t dropped_frames = 0;
    const phairdj::RecorderError error =
        engine->recorder->stop(&frames_written, &dropped_frames);

    if (out_frames_written) *out_frames_written = frames_written;
    if (out_dropped_frames) *out_dropped_frames = dropped_frames;

    return error == phairdj::RecorderError::None ? PhairdjResult_Ok
                                                 : PhairdjResult_Io;
}

bool phairdj_engine_is_recording(PhairdjEngine* engine) {
    if (!engine || !engine->recorder) return false;
    return engine->recorder->is_recording();
}

uint64_t phairdj_engine_recorded_frames(PhairdjEngine* engine) {
    if (!engine || !engine->recorder) return 0;
    return engine->recorder->recorded_frames();
}
