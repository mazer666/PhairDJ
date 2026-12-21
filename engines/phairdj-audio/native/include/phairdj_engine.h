// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * phairdj_engine.h — Public C ABI for the PhairDJ audio engine.
 *
 * This header is the contract between the C++ audio engine and the Rust
 * phairdj-engine-bridge crate.  Every function uses C linkage so that Rust's
 * FFI can bind it without a C++ name-mangling layer.
 *
 * Rules:
 *   - No C++ types in this header (no std::, no templates, no references).
 *   - All returned pointers are owned by the caller unless stated otherwise.
 *   - Functions that can fail return PhairdjResult; PhairdjResult_Ok means success.
 */

#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -------------------------------------------------------------------------
   Result codes
------------------------------------------------------------------------- */

/** Numeric result codes returned by fallible engine functions. */
typedef enum {
    PhairdjResult_Ok          = 0, /**< Success. */
    PhairdjResult_InvalidArg  = 1, /**< A function argument was out of range. */
    PhairdjResult_NotReady    = 2, /**< Engine not yet initialised. */
    PhairdjResult_Io          = 3, /**< File or device I/O error. */
    PhairdjResult_Internal    = 4, /**< Unexpected internal error. */
} PhairdjResult;

/* -------------------------------------------------------------------------
   Engine configuration
------------------------------------------------------------------------- */

/** Configuration passed to phairdj_engine_create. */
typedef struct {
    uint32_t sample_rate;  /**< Output sample rate in Hz (e.g. 44100). */
    uint32_t buffer_size;  /**< Frames per audio callback buffer (e.g. 128). */
    uint32_t channel_count;/**< Output channel count (2 = stereo). */
} PhairdjEngineConfig;

/* -------------------------------------------------------------------------
   Engine lifecycle
------------------------------------------------------------------------- */

/** Opaque handle to the audio engine.  Caller owns and must call destroy. */
typedef struct PhairdjEngine PhairdjEngine;

/**
 * Create and initialise a new audio engine instance.
 *
 * Returns NULL if initialisation fails (e.g. no audio device available).
 * The caller is responsible for calling phairdj_engine_destroy.
 */
PhairdjEngine* phairdj_engine_create(const PhairdjEngineConfig* config);

/** Release all resources held by the engine.  The pointer must not be used
    after this call. */
void phairdj_engine_destroy(PhairdjEngine* engine);

/* -------------------------------------------------------------------------
   Deck control  (deck_index: 0 = Deck A, 1 = Deck B)
------------------------------------------------------------------------- */

/**
 * Load an audio file onto a deck.
 *
 * Returns immediately; decoding runs on a background thread.
 * The deck emits a "ready" event via the registered callback when done.
 */
PhairdjResult phairdj_engine_load(PhairdjEngine* engine,
                           uint32_t   deck_index,
                           const char* file_path);

/**
 * Load 4 separated stems onto a deck.
 */
PhairdjResult phairdj_engine_load_stems(PhairdjEngine* engine,
                                uint32_t   deck_index,
                                const char* path_main,
                                const char* path_v,
                                const char* path_d,
                                const char* path_b,
                                const char* path_o);

/** Start playback on a deck. */
PhairdjResult phairdj_engine_play(PhairdjEngine* engine, uint32_t deck_index);

/** Pause playback.  Position is retained. */
PhairdjResult phairdj_engine_pause(PhairdjEngine* engine, uint32_t deck_index);

/**
 * Seek to an absolute position in frames.
 *
 * Sample-accurate.  No audible click if called while paused; a small
 * smoothing ramp is applied if called during playback.
 */
PhairdjResult phairdj_engine_seek(PhairdjEngine* engine,
                           uint32_t   deck_index,
                           uint64_t   position_frames);

/** Return the current playback position in frames. */
uint64_t phairdj_engine_position(PhairdjEngine* engine, uint32_t deck_index);

/* -------------------------------------------------------------------------
   Mixer controls  (all values normalised 0.0–1.0)
------------------------------------------------------------------------- */

/** Set the channel fader for a deck (0.0 = mute, 1.0 = unity). */
void phairdj_engine_set_fader(PhairdjEngine* engine, uint32_t deck_index, float value);

/** Set the crossfader position (0.0 = Deck A, 1.0 = Deck B). */
void phairdj_engine_set_crossfader(PhairdjEngine* engine, float value);

/** Set the gain for an individual stem on a deck.
    stem_index: 0=vocals 1=drums 2=bass 3=other */
void phairdj_engine_set_stem_gain(PhairdjEngine* engine,
                               uint32_t   deck_index,
                               uint32_t   stem_index,
                               float      value);

/** Set the master output gain (0.0 = mute, 1.0 = unity). */
void phairdj_engine_set_master_gain(PhairdjEngine* engine, float value);

/* -------------------------------------------------------------------------
   Status queries
------------------------------------------------------------------------- */

/** Returns 1 if the deck is currently playing, 0 otherwise. */
int phairdj_engine_is_playing(PhairdjEngine* engine, uint32_t deck_index);

/** Returns 1 if a file is loaded on the deck, 0 otherwise. */
int phairdj_engine_is_loaded(PhairdjEngine* engine, uint32_t deck_index);

/** Returns 1 if the audio output stream is running, 0 otherwise. */
int phairdj_engine_is_running(PhairdjEngine* engine);

/* -------------------------------------------------------------------------
   BPM analysis  (run on a background thread, not in the audio callback)
------------------------------------------------------------------------- */

/**
 * Detect BPM from raw PCM samples and store the beatgrid for a deck.
 *
 * `samples` is interleaved stereo float, `frame_count` stereo frames.
 * This is a blocking call — run it from a worker thread, not the UI thread.
 */
PhairdjResult phairdj_engine_analyse_bpm(PhairdjEngine*   engine,
                                   uint32_t     deck_index,
                                   const float* samples,
                                   uint64_t     frame_count);

/**
 * Return the last detected BPM for a deck.
 * Returns 0.0 if no analysis has been performed yet.
 */
float phairdj_engine_get_bpm(PhairdjEngine* engine, uint32_t deck_index);

/* -------------------------------------------------------------------------
   Tempo control  (vinyl-style: changes speed and pitch together)
------------------------------------------------------------------------- */

/**
 * Set the playback speed ratio for a deck.
 *
 * 1.0 = original speed.  1.05 = 5 % faster.  0.95 = 5 % slower.
 * Clamped internally to [0.5, 2.0].  Realtime-safe.
 */
void phairdj_engine_set_tempo_ratio(PhairdjEngine* engine,
                                 uint32_t   deck_index,
                                 float      ratio);

/**
 * Return the current tempo ratio for a deck (default 1.0).
 */
float phairdj_engine_get_tempo_ratio(PhairdjEngine* engine, uint32_t deck_index);

/* -------------------------------------------------------------------------
   Waveform analysis  (run on a background thread, not in the audio callback)
------------------------------------------------------------------------- */

/**
 * Compute waveform peak data for a loaded deck.
 *
 * Does a fresh decode pass over the file and fills two caller-allocated
 * arrays of `num_bins` floats each:
 *   `out_min[i]` — minimum (negative) amplitude in bin i.
 *   `out_max[i]` — maximum (positive) amplitude in bin i.
 *
 * Blocking call — run from a worker thread.
 * Returns PhairdjResult_NotReady if no file has been loaded on the deck yet.
 */
PhairdjResult phairdj_engine_compute_waveform(PhairdjEngine* engine,
                                       uint32_t   deck_index,
                                       uint32_t   num_bins,
                                       float*     out_min,
                                       float*     out_max);

/**
 * Compute stem waveform peak data.
 *
 * Like compute_waveform, but returns 4 arrays of `num_bins` floats
 * representing the absolute peak amplitudes for vocals, drums, bass,
 * and other, respectively.
 * Returns PhairdjResult_NotReady if stems are not loaded for this deck.
 */
PhairdjResult phairdj_engine_compute_stem_waveforms(PhairdjEngine* engine,
                                            uint32_t   deck_index,
                                            uint32_t   num_bins,
                                            float*     out_v,
                                            float*     out_d,
                                            float*     out_b,
                                            float*     out_o);

/**
 * Return the total number of frames in the currently-loaded file.
 * Returns 0 if no file is loaded.
 */
uint64_t phairdj_engine_total_frames(PhairdjEngine* engine, uint32_t deck_index);

#ifdef __cplusplus
} /* extern "C" */
#endif
