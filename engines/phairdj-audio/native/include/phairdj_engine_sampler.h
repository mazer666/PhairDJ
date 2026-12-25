// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * phairdj_engine_sampler.h — Performance sampler and master mix recording
 * of the PhairDJ audio engine.
 *
 * This header is part of the public C ABI.  It is included by
 * `phairdj_engine.h`, which remains the single entry point of the ABI:
 * including that header still exports exactly the same declarations.
 */

#pragma once

#include "phairdj_engine_types.h"

#ifdef __cplusplus
extern "C" {
#endif

/* -------------------------------------------------------------------------
   Performance sampler  (pad slots 0 … PHAIRDJ_SAMPLER_SLOT_COUNT - 1)
------------------------------------------------------------------------- */

/**
 * Load an audio file into a sampler pad.
 *
 * The file is decoded on the calling thread; the audio callback picks the
 * result up without a lock.  Returns PhairdjResult_InvalidArg for an invalid
 * slot and PhairdjResult_Io when the file cannot be decoded.
 */
PhairdjResult phairdj_engine_load_sample(PhairdjEngine* engine,
                                          uint32_t   slot,
                                          const char* file_path);

/**
 * Trigger a sampler pad.
 *
 * Returns PhairdjResult_NotReady when the pad holds no sample.
 */
PhairdjResult phairdj_engine_trigger_sample(PhairdjEngine* engine, uint32_t slot);

/** Stop a sampler pad. */
PhairdjResult phairdj_engine_stop_sample(PhairdjEngine* engine, uint32_t slot);

/** Set the linear gain of a sampler pad (clamped to 0.0 … 2.0). */
PhairdjResult phairdj_engine_set_sample_gain(PhairdjEngine* engine,
                                              uint32_t   slot,
                                              float      linear_gain);

/** Enable or disable the loop of a sampler pad. */
PhairdjResult phairdj_engine_set_sample_loop(PhairdjEngine* engine,
                                             uint32_t   slot,
                                             int        loop_enabled);

/** Returns 1 while the sampler pad plays, 0 otherwise. */
int phairdj_engine_is_sample_playing(PhairdjEngine* engine, uint32_t slot);

/* -------------------------------------------------------------------------
   Master mix recording  (the master output behind the peak limiter)
------------------------------------------------------------------------- */

/**
 * Start recording the master mix into `path_utf8`.
 *
 * The file is written as a WAV (24 bit PCM, stereo) at the sample rate of
 * the engine.  The capture is lock-free: the audio callback copies into a
 * pre-allocated ring buffer, a writer thread writes the file.
 * Returns PhairdjResult_Ok on success, PhairdjResult_NotReady when a
 * recording already runs and PhairdjResult_Io when the file cannot be
 * opened.
 */
int32_t phairdj_engine_start_recording(PhairdjEngine* engine, const char* path_utf8);

/**
 * Stop the recording, write the remaining frames and close the file.
 *
 * `out_frames_written` receives the number of frames written to the file
 * and `out_dropped_frames` the number of frames the capture had to drop
 * because the writer fell behind.  Both pointers may be null.  Stopping
 * while no recording runs is safe.
 */
int32_t phairdj_engine_stop_recording(PhairdjEngine* engine,
                                       uint64_t* out_frames_written,
                                       uint64_t* out_dropped_frames);

/** Returns true while a recording runs. */
bool phairdj_engine_is_recording(PhairdjEngine* engine);

/** Frames of the master output captured since the recording started. */
uint64_t phairdj_engine_recorded_frames(PhairdjEngine* engine);

#ifdef __cplusplus
} /* extern "C" */
#endif
