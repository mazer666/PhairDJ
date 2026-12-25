// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * phairdj_engine_preview.h — The library preview of the PhairDJ audio engine.
 *
 * The preview auditions a track of the library: it plays on the cue bus — the
 * headphones — and on nothing else.  The house output never carries the
 * preview, and neither deck is disturbed by it.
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
   Library preview  (the audition of a track on the cue bus)
------------------------------------------------------------------------- */

/**
 * Start the preview of a track of the library.
 *
 * The file is decoded on the calling thread and the preview plays on the cue
 * bus — the headphones.  The house output never carries the preview, and
 * neither deck is disturbed by it.  A preview that is already running is
 * replaced by the new one.
 *
 * Only the beginning of the track is decoded (30 seconds); a preview is an
 * audition, not a playback.
 *
 * The preview follows the fate of the cue bus: it is heard through the cue
 * output stream, the second output device of the engine.  An engine without
 * a cue device carries the cue bus in the offline cue render only.
 *
 * Returns PhairdjResult_InvalidArg for a null handle or a null path and
 * PhairdjResult_Io when the file cannot be decoded.
 */
PhairdjResult phairdj_engine_start_preview(PhairdjEngine* engine,
                                            const char*   utf8_path);

/**
 * Stop the preview.
 *
 * The cue bus falls silent at once.  Stopping while no preview runs is safe.
 */
void phairdj_engine_stop_preview(PhairdjEngine* engine);

/**
 * Returns 1 while the preview plays, 0 otherwise.
 *
 * A null handle returns 0.
 */
int phairdj_engine_is_previewing(const PhairdjEngine* engine);

#ifdef __cplusplus
} /* extern "C" */
#endif
