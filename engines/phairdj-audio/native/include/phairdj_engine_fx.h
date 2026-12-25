// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * phairdj_engine_fx.h — The DJ effects of a deck (C ABI).
 *
 * The effect rack of a deck carries four effects: the stereo echo/delay,
 * the stereo reverb, the stereo flanger and the stereo phaser.  Every one
 * of them sits behind the equaliser and the channel filter and in front of
 * the channel fader, so the cue bus and the master output both carry it.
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
 * Set the stereo echo of a deck.
 *
 * The echo sits behind the equaliser and the channel filter and in front of
 * the channel fader, so the cue bus and the master output both carry it.
 *
 *   wet       — amount of the echo added to the dry signal (0.0 … 1.0).
 *   feedback  — feedback of the delay line (0.0 … 0.9).
 *   delay_ms  — delay time of the echo in milliseconds (20 … 1500).
 *
 * Values outside the accepted range are clamped to the nearest end
 * position.  Returns PhairdjResult_InvalidArg for an invalid deck index.
 */
PhairdjResult phairdj_engine_set_fx_echo(PhairdjEngine* engine,
                                          uint32_t   deck_index,
                                          float      wet,
                                          float      feedback,
                                          float      delay_ms);

/**
 * Set the stereo reverb of a deck.
 *
 * The reverb sits behind the echo, so its tail carries the echoes as well.
 *
 *   wet   — amount of the reverb added to the dry signal (0.0 … 1.0).
 *   decay — decay of the room, the feedback of the comb filters (0.0 … 0.95).
 *
 * Values outside the accepted range are clamped to the nearest end
 * position.  Returns PhairdjResult_InvalidArg for an invalid deck index.
 */
PhairdjResult phairdj_engine_set_fx_reverb(PhairdjEngine* engine,
                                            uint32_t   deck_index,
                                            float      wet,
                                            float      decay);

/**
 * Set the stereo flanger of a deck.
 *
 * The flanger sits behind the equaliser and the channel filter and in front
 * of the channel fader, so the cue bus and the master output both carry it.
 *
 *   wet       — amount of the flanger added to the dry signal (0.0 … 1.0).
 *   rate_hz   — rate of the LFO in Hz (0.05 … 8.0).
 *   depth     — depth of the modulation (0.0 … 1.0).
 *   feedback  — feedback of the delay line (0.0 … 0.9).
 *
 * Values outside the accepted range are clamped to the nearest end
 * position.  Returns PhairdjResult_InvalidArg for an invalid deck index.
 */
PhairdjResult phairdj_engine_set_fx_flanger(PhairdjEngine* engine,
                                             uint32_t   deck_index,
                                             float      wet,
                                             float      rate_hz,
                                             float      depth,
                                             float      feedback);

/**
 * Set the stereo phaser of a deck.
 *
 * The phaser sits behind the equaliser and the channel filter and in front
 * of the channel fader, so the cue bus and the master output both carry it.
 *
 *   wet       — amount of the phaser added to the dry signal (0.0 … 1.0).
 *   rate_hz   — rate of the LFO in Hz (0.05 … 8.0).
 *   depth     — depth of the modulation (0.0 … 1.0).
 *   feedback  — feedback of the cascade (0.0 … 0.9).
 *
 * Values outside the accepted range are clamped to the nearest end
 * position.  Returns PhairdjResult_InvalidArg for an invalid deck index.
 */
PhairdjResult phairdj_engine_set_fx_phaser(PhairdjEngine* engine,
                                            uint32_t   deck_index,
                                            float      wet,
                                            float      rate_hz,
                                            float      depth,
                                            float      feedback);

#ifdef __cplusplus
} /* extern "C" */
#endif
