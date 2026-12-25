// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * phairdj_engine_types.h — Result codes, configuration and enumerations of
 * the PhairDJ audio engine.
 *
 * This header is part of the public C ABI.  It is included by
 * `phairdj_engine.h`, which remains the single entry point of the ABI:
 * including that header still exports exactly the same declarations.
 *
 * Rules: no C++ types here (no std::, no templates, no references).
 */

#pragma once

#include <stdint.h>
#include <stdbool.h>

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

/** Largest block phairdj_engine_render_block accepts, in frames. */
#define PHAIRDJ_MAX_RENDER_FRAMES 4096

/** Number of equaliser bands per deck (0 = low, 1 = mid, 2 = high). */
#define PHAIRDJ_EQ_BAND_COUNT 3

/** Number of cue slots per deck. */
#define PHAIRDJ_CUE_SLOT_COUNT 8

/** Number of performance sampler pads. */
#define PHAIRDJ_SAMPLER_SLOT_COUNT 4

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

/* -------------------------------------------------------------------------
   Crossfader curve
------------------------------------------------------------------------- */

/**
 * The curve the crossfader follows.
 *
 * The curve is described with the crossfader position in the -1 … +1
 * notation: -1 is Deck A, 0 the centre, +1 is Deck B.  The ScratchCut curve
 * keeps both decks at unity until the outer 12 % of the travel and cuts them
 * there.
 */
typedef enum {
    PhairdjCrossfaderCurve_ConstantPower = 0, /**< Equal power (cos/sin). */
    PhairdjCrossfaderCurve_Linear       = 1, /**< Linear blend. */
    PhairdjCrossfaderCurve_ScratchCut    = 2, /**< Steep cut in the outer 12 %. */
} PhairdjCrossfaderCurve;

#ifdef __cplusplus
} /* extern "C" */
#endif
