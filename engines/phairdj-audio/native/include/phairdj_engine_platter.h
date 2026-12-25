// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * phairdj_engine_platter.h — The platter controls of a deck (C ABI).
 *
 * A DJ turns the platter of a deck and lays the hand on it to stop the
 * record.  The engine offers the two controls this needs:
 *
 *   - the *jog bend*: a multiplier of the effective playback speed that
 *     sits next to the tempo ratio.  It bends the tempo while the platter
 *     is touched and disappears again when the hand leaves it, so the
 *     tempo slider of the user keeps its value.
 *   - the *vinyl brake*: a deceleration ramp that brings the deck to a
 *     stop and pauses it cleanly.
 *
 * The declarations live in their own header so that every file of the ABI
 * stays readable; phairdj_engine.h includes this header and therefore
 * exports exactly the same declarations as before.
 *
 * Rules: no C++ types here, every function uses C linkage, and a value
 * outside the accepted range is clamped to the nearest end position.
 */

#pragma once

#include <stdint.h>

#include "phairdj_engine_types.h"

#ifdef __cplusplus
extern "C" {
#endif

/**
 * Set the jog bend of a deck.
 *
 * The jog bend multiplies the effective playback speed of the deck; it does
 * not touch the tempo ratio of the user, so the tempo slider keeps its
 * value while the platter is bent.
 *
 *   bend_ratio — 1.0 = normal speed, 1.05 = 5 % faster, 0.95 = 5 % slower.
 *                Clamped to the range 0.5 … 1.5.
 *
 * Returns PhairdjResult_InvalidArg for a null handle or an invalid deck
 * index.  Realtime-safe: the value is written to an atomic and read by the
 * audio callback.
 */
PhairdjResult phairdj_engine_set_jog_bend(PhairdjEngine* engine,
                                           uint32_t   deck_index,
                                           float      bend_ratio);

/**
 * Read the jog bend of a deck (1.0 = neutral).
 *
 * A null handle or an invalid deck index reports 1.0.
 */
float phairdj_engine_get_jog_bend(PhairdjEngine* engine, uint32_t deck_index);

/**
 * Start the vinyl brake of a deck.
 *
 * The deck decelerates smoothly from its current speed to a stop over
 * `duration_ms` and pauses itself when the ramp ends; the ramp is reset
 * afterwards, so the next play starts at the normal speed again.
 *
 *   duration_ms — length of the ramp in milliseconds (50 … 4000).  Values
 *                 outside the range are clamped to the nearest end
 *                 position.
 *
 * Returns PhairdjResult_InvalidArg for a null handle or an invalid deck
 * index, and PhairdjResult_NotReady when the deck does not play — there is
 * nothing to brake.  Realtime-safe: the request is written to an atomic
 * and picked up by the audio callback.
 */
PhairdjResult phairdj_engine_vinyl_brake(PhairdjEngine* engine,
                                          uint32_t   deck_index,
                                          uint32_t   duration_ms);

/**
 * Returns 1 while the vinyl brake of the deck runs, 0 otherwise.
 */
int phairdj_engine_is_vinyl_braking(PhairdjEngine* engine, uint32_t deck_index);

#ifdef __cplusplus
} /* extern "C" */
#endif
