// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * phairdj_engine_analysis.h — Tempo, key and waveform analysis of the
 * PhairDJ audio engine.
 *
 * This header is part of the public C ABI.  It is included by
 * `phairdj_engine.h`, which remains the single entry point of the ABI:
 * including that header still exports exactly the same declarations.
 *
 * Every function of this group runs on a background thread, never in the
 * audio callback: they decode the material again and are far too slow for
 * the realtime path.
 */

#pragma once

#include "phairdj_engine_types.h"

#ifdef __cplusplus
extern "C" {
#endif

/* -------------------------------------------------------------------------
   BPM analysis  (run on a background thread, not in the audio callback)
------------------------------------------------------------------------- */

/**
 * Detect BPM from raw PCM samples and store the beatgrid for a deck.
 *
 * `samples` is interleaved stereo float, `frame_count` stereo frames.  This
 * is a blocking call — run it from a worker thread, not the UI thread.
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
   Offline file analysis  (run on a background thread, not in the audio callback)
------------------------------------------------------------------------- */

/**
 * Analyse an audio file offline: estimate its tempo and the position of its
 * first beat.
 *
 * The file is decoded locally (never over the network) and the tempo is
 * estimated with the same detector the decks use.  No engine instance is
 * needed for the call.
 *
 *   file_path            — path of the file to analyse.
 *   out_bpm              — estimated tempo in beats per minute.
 *   out_first_beat_frame — frame of the first beat, counted in frames of
 *                          `out_sample_rate`.
 *   out_sample_rate      — sample rate of the analysis; the file is analysed
 *                          at its native rate, so the estimate does not
 *                          depend on the sample rate of the engine.
 *   out_total_frames     — total number of frames of the file.
 *   out_reliable         — 1 when the tempo estimate is confident, 0 when it
 *                          is a fallback value.
 *   out_integrated_lufs  — K-weighted integrated loudness of the whole file
 *                          in LUFS (ITU-R BS.1770-4).  May be null.
 *   out_peak_dbfs        — sample peak of the file in dBFS.  May be null.
 *   out_true_peak_dbfs   — true peak of the file in dBFS.  May be null.
 *
 * The first five output pointers must be non-null.  Returns
 * PhairdjResult_InvalidArg for a null pointer and PhairdjResult_Io when the
 * file cannot be opened or decoded.  Blocking call — run it from a worker
 * thread, never from the UI thread.
 */
PhairdjResult phairdj_engine_analyse_file(const char* file_path,
                                           float*     out_bpm,
                                           uint64_t*  out_first_beat_frame,
                                           uint32_t*  out_sample_rate,
                                           uint64_t*  out_total_frames,
                                           int*       out_reliable,
                                           float*     out_integrated_lufs,
                                           float*     out_peak_dbfs,
                                           float*     out_true_peak_dbfs);

/**
 * Analyse an audio file offline: estimate its musical key.
 *
 * Writes the key name ("C", "F#m", …) NUL-terminated into `key_buf`; `buf_len`
 * must hold at least 4 bytes.  Returns PhairdjResult_InvalidArg for a null
 * pointer and for a too small buffer, PhairdjResult_Io when the file cannot be
 * opened or decoded.  Blocking call — run it from a worker thread.
 */
PhairdjResult phairdj_engine_analyse_file_key(const char* file_path,
                                               char*      key_buf,
                                               uint32_t   buf_len);

/* -------------------------------------------------------------------------
   Waveform analysis  (run on a background thread, not in the audio callback)
------------------------------------------------------------------------- */

/**
 * Compute waveform peak data for a loaded deck.
 *
 * Does a fresh decode pass over the file and fills two caller-allocated
 * arrays of `num_bins` floats each: `out_min[i]` — the minimum (negative)
 * amplitude in bin i, `out_max[i]` — the maximum (positive) amplitude.
 * Blocking call — run from a worker thread.  Returns PhairdjResult_NotReady
 * if no file has been loaded on the deck yet.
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
 * representing the absolute peak amplitudes for vocals, drums, bass, and
 * other.  Returns PhairdjResult_NotReady if stems are not loaded.
 */
PhairdjResult phairdj_engine_compute_stem_waveforms(PhairdjEngine* engine,
                                            uint32_t   deck_index,
                                            uint32_t   num_bins,
                                            float*     out_v,
                                            float*     out_d,
                                            float*     out_b,
                                            float*     out_o);

/**
 * Compute waveform peak data for a file, without a deck: fills `out_min` and
 * `out_max` (num_bins floats each) and reports the rate of the file in
 * `out_sample_rate` (may be null).
 */
PhairdjResult phairdj_engine_compute_waveform_file(const char* file_path,
                                                    uint32_t   num_bins,
                                                    float*     out_min,
                                                    float*     out_max,
                                                    uint32_t*  out_sample_rate);

/**
 * Return the total number of frames in the currently-loaded file.
 * Returns 0 if no file is loaded.
 */
uint64_t phairdj_engine_total_frames(PhairdjEngine* engine, uint32_t deck_index);

#ifdef __cplusplus
} /* extern "C" */
#endif
