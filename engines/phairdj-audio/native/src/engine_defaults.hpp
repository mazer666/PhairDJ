// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/**
 * engine_defaults.hpp — Named defaults of the native audio engine.
 *
 * Single source of truth for every tunable constant of the audio chain.
 *
 * The native engine has no configuration file of its own: the values below
 * are the defaults the C++ layer starts with, and every one of them can be
 * overridden at runtime through the C ABI setters (for example
 * `phairdj_engine_set_smoothing_ms`).  The Rust facade reads the same
 * defaults and never re-declares them, so there is exactly one copy of each
 * constant in the repository.
 */

#pragma once

#include <cstdint>

namespace phairdj {
namespace defaults {

/** Ramp time of every continuous mixer parameter (MIXER-006). */
constexpr double SMOOTHING_MS = 10.0;

/** Accepted range of the ramp time, in milliseconds. */
constexpr double SMOOTHING_MIN_MS = 0.1;
constexpr double SMOOTHING_MAX_MS = 100.0;

/** Centre frequency of the three equaliser bands (MIXER-001). */
constexpr double EQ_LOW_HZ = 100.0;
constexpr double EQ_MID_HZ = 1000.0;
constexpr double EQ_HIGH_HZ = 10000.0;

/** Q factor of the equaliser bands. */
constexpr double EQ_SHELF_Q = 0.70710678118654752;  // Butterworth
constexpr double EQ_MID_Q = 0.9;

/** Gain range of the equaliser bands in dB (MIXER-001, AC 2). */
constexpr double EQ_MIN_DB = -40.0;
constexpr double EQ_MAX_DB = 10.0;

/** Linear gain that corresponds to 0 dB. */
constexpr float EQ_UNITY_GAIN = 1.0f;

/** Highest linear gain the equaliser accepts (+10 dB). */
constexpr float EQ_MAX_LINEAR_GAIN = 3.16227766f;  // 10^(10/20)

/** Linear gain of a killed band: the band is fully attenuated. */
constexpr float EQ_KILL_GAIN = 0.0f;

/** Cutoff range of the channel filter in Hz (MIXER-002). */
constexpr double FILTER_MIN_HZ = 50.0;
constexpr double FILTER_MAX_HZ = 20000.0;

/** Lower edge of the high-pass section: at it the high-pass is neutral. */
constexpr double FILTER_HP_MIN_HZ = 20.0;

/** Resonance (Q) of the filter sections. */
constexpr double FILTER_DEFAULT_Q = 0.70710678118654752;  // Butterworth
constexpr double FILTER_MIN_Q = 0.5;
constexpr double FILTER_MAX_Q = 10.0;

/** Peak meter decay in dB per second (AC-M2-09). */
constexpr double METER_DECAY_DB_PER_SEC = 20.0;

/** Frames between two updates of the biquad coefficients. */
constexpr uint32_t COEFF_UPDATE_FRAMES = 8;

/** Number of cue slots per deck (DECK-003, AC 1). */
constexpr int CUE_SLOT_COUNT = 8;

/** Highest accepted channel-fader value (unity plus 50 % headroom). */
constexpr float FADER_MAX_GAIN = 1.5f;

// ---------------------------------------------------------------------------
// Channel trim (per deck)
//
// The trim is a linear gain in front of the equaliser, the channel filter
// and the DJ effects.  It therefore scales the deck output and the
// pre-fader tap of the cue bus alike.  A change is ramped, so the trim
// never clicks (MIXER-006).
// ---------------------------------------------------------------------------

/** Lowest accepted channel trim (linear gain, about -12 dB). */
constexpr float TRIM_MIN = 0.25f;

/** Highest accepted channel trim (linear gain, about +6 dB). */
constexpr float TRIM_MAX = 2.0f;

/** Channel trim the engine starts with (0 dB). */
constexpr float TRIM_DEFAULT = 1.0f;

/** Highest accepted master gain. */
constexpr float MASTER_MAX_GAIN = 1.5f;

/** Ceiling of the master limiter (-0.3 dBFS). */
constexpr float LIMITER_CEILING = 0.966f;

/** Knee of the limiter's soft ceiling, as a fraction of the ceiling. */
constexpr float LIMITER_KNEE_RATIO = 0.8f;

/** Release time of the limiter's peak envelope, in milliseconds. */
constexpr double LIMITER_ENVELOPE_RELEASE_MS = 50.0;

/** Attack time of the limiter's gain reduction, in milliseconds. */
constexpr double LIMITER_ATTACK_MS = 0.3;

/** Release time of the limiter's gain reduction, in milliseconds. */
constexpr double LIMITER_GAIN_RELEASE_MS = 120.0;

/**
 * Default blend of the cue bus (AUDIO-009).
 *
 * 0.0 = the cue signal only, 1.0 = the master signal only.  Values in
 * between mix the two.
 */
constexpr float CUE_MIX_DEFAULT = 0.0f;

/** Default gain of the cue bus (AUDIO-009). */
constexpr float CUE_GAIN_DEFAULT = 0.8f;

/** Accepted range of the cue blend. */
constexpr float CUE_MIX_MIN = 0.0f;
constexpr float CUE_MIX_MAX = 1.0f;

/** Accepted range of the cue gain. */
constexpr float CUE_GAIN_MIN = 0.0f;
constexpr float CUE_GAIN_MAX = 1.5f;

/**
 * Default state of the split cue (Wave 19A).
 *
 * false = the normal cue bus: the cue signal and the master signal are
 * blended and play on both channels of the headphones.  true = the split
 * cue: the cue bus plays on the left channel, the master bus on the right.
 */
constexpr bool CUE_SPLIT_DEFAULT = false;

// ---------------------------------------------------------------------------
// Crossfader curve (MIXER-003)
//
// The curve is described with the crossfader position in the -1 … +1
// notation: -1 is Deck A, 0 the centre, +1 is Deck B.
// ---------------------------------------------------------------------------

/**
 * Width of the cut region of the ScratchCut curve.
 *
 * The value is a fraction of the crossfader travel: the curve keeps a deck at
 * unity until the last 12 % and cuts it to silence there.
 */
constexpr float CROSSFADER_SCRATCH_CUT_WIDTH = 0.12f;

// ---------------------------------------------------------------------------
// Performance sampler: four stereo sample pads
//
// The pads are mixed into the master bus before the peak limiter.
// ---------------------------------------------------------------------------

/** Number of performance sampler pads (mirrors PHAIRDJ_SAMPLER_SLOT_COUNT). */
constexpr int SAMPLER_SLOT_COUNT = 4;

/** Accepted range of the linear gain of a sampler pad. */
constexpr float SAMPLER_GAIN_MIN = 0.0f;
constexpr float SAMPLER_GAIN_MAX = 2.0f;

/** Default linear gain of a sampler pad (1.0 = unity). */
constexpr float SAMPLER_GAIN_DEFAULT = 1.0f;

// ---------------------------------------------------------------------------
// Library preview: the audition of a track from the library
//
// The preview is mixed into the cue bus and into nothing else.
// ---------------------------------------------------------------------------

/**
 * Length of the preview of a library track, in seconds.
 *
 * The preview decodes the beginning of the track only: an audition has to
 * show the intro of a track, and a whole track would cost far more memory
 * than the audition needs.
 */
constexpr float PREVIEW_MAX_SECONDS = 30.0f;

// ---------------------------------------------------------------------------
// DJ effects: stereo echo/delay and Schroeder reverb
//
// The effects are per deck and sit behind the equaliser and the channel
// filter, in front of the channel fader.
// ---------------------------------------------------------------------------

/** Accepted range of the wet mix of an effect (0.0 = dry, 1.0 = full effect). */
constexpr float FX_WET_MIN = 0.0f;
constexpr float FX_WET_MAX = 1.0f;

/** Wet mix of the echo the engine starts with (the effect is off). */
constexpr float FX_ECHO_WET_DEFAULT = 0.0f;

/** Accepted range of the echo feedback. */
constexpr float FX_ECHO_FEEDBACK_MIN = 0.0f;
constexpr float FX_ECHO_FEEDBACK_MAX = 0.9f;

/** Echo feedback the engine starts with. */
constexpr float FX_ECHO_FEEDBACK_DEFAULT = 0.35f;

/** Accepted range of the echo delay time, in milliseconds. */
constexpr double FX_ECHO_DELAY_MIN_MS = 20.0;
constexpr double FX_ECHO_DELAY_MAX_MS = 1500.0;

/** Echo delay time the engine starts with, in milliseconds. */
constexpr double FX_ECHO_DELAY_DEFAULT_MS = 250.0;

/** Wet mix of the reverb the engine starts with (the effect is off). */
constexpr float FX_REVERB_WET_DEFAULT = 0.0f;

/** Accepted range of the reverb decay (the feedback of the comb filters). */
constexpr float FX_REVERB_DECAY_MIN = 0.0f;
constexpr float FX_REVERB_DECAY_MAX = 0.95f;

/** Reverb decay the engine starts with. */
constexpr float FX_REVERB_DECAY_DEFAULT = 0.6f;

/**
 * Highest sample rate the effect buffers are dimensioned for.
 *
 * The supported rates are 44.1, 48, 88.2 and 96 kHz (see `config/`); the
 * buffers are sized for the highest of them so that a rate change never
 * reallocates a line.
 */
constexpr double FX_MAX_SAMPLE_RATE = 96000.0;

/** Frames of the echo delay line (1.5 s at `FX_MAX_SAMPLE_RATE`). */
constexpr uint32_t FX_ECHO_MAX_FRAMES = 144000;

/**
 * Wet mix below which an effect counts as silent.
 *
 * Below that value the effect takes the fast path: the signal is not read
 * from the lines and not mixed back.
 */
constexpr float FX_WET_EPSILON = 1e-4f;

// ---------------------------------------------------------------------------
// Modulated effects (flanger and phaser)
//
// The flanger and the phaser are modulation effects: a low frequency
// oscillator moves a parameter of the effect.  The ranges below are the
// accepted ranges of the control API; a value outside them is clamped.
// ---------------------------------------------------------------------------

/** Accepted range of the rate of the modulation LFO, in Hz. */
constexpr float FX_MODULATION_RATE_MIN_HZ = 0.05f;
constexpr float FX_MODULATION_RATE_MAX_HZ = 8.0f;

/** Rate of the modulation LFO the engine starts with, in Hz. */
constexpr float FX_MODULATION_RATE_DEFAULT_HZ = 0.5f;

/** Accepted range of the depth of the modulation (0.0 = static, 1.0 = full). */
constexpr float FX_MODULATION_DEPTH_MIN = 0.0f;
constexpr float FX_MODULATION_DEPTH_MAX = 1.0f;

/** Depth of the modulation the engine starts with. */
constexpr float FX_MODULATION_DEPTH_DEFAULT = 0.5f;

/**
 * Offset of the right channel of the modulation, in cycles.
 *
 * A quarter of a cycle puts the two channels of an effect apart, so the
 * stereo image moves instead of standing still.
 */
constexpr double FX_STEREO_LFO_OFFSET_CYCLES = 0.25;

/** Wet mix of the flanger the engine starts with (the effect is off). */
constexpr float FX_FLANGER_WET_DEFAULT = 0.0f;

/** Accepted range of the feedback of the flanger. */
constexpr float FX_FLANGER_FEEDBACK_MIN = 0.0f;
constexpr float FX_FLANGER_FEEDBACK_MAX = 0.9f;

/** Feedback of the flanger the engine starts with. */
constexpr float FX_FLANGER_FEEDBACK_DEFAULT = 0.5f;

/** Delay time of the flanger without modulation, in milliseconds. */
constexpr double FX_FLANGER_BASE_DELAY_MS = 2.0;

/** Largest delay the modulation of the flanger adds, in milliseconds. */
constexpr double FX_FLANGER_MAX_SWEEP_MS = 6.0;

/** Shortest delay the flanger uses, in milliseconds. */
constexpr double FX_FLANGER_MIN_DELAY_MS = 0.1;

/**
 * Frames of the delay line of the flanger.
 *
 * The line holds the base delay and the full sweep at the highest supported
 * sample rate (96 kHz), so a rate change never reallocates it.
 */
constexpr uint32_t FX_FLANGER_MAX_FRAMES = 4096;

/** Wet mix of the phaser the engine starts with (the effect is off). */
constexpr float FX_PHASER_WET_DEFAULT = 0.0f;

/** Accepted range of the feedback of the phaser. */
constexpr float FX_PHASER_FEEDBACK_MIN = 0.0f;
constexpr float FX_PHASER_FEEDBACK_MAX = 0.9f;

/** Feedback of the phaser the engine starts with. */
constexpr float FX_PHASER_FEEDBACK_DEFAULT = 0.5f;

/** Corner frequency of the all-pass filters of the phaser, in Hz. */
constexpr double FX_PHASER_CENTER_HZ = 800.0;

/** Octaves the corner frequency of the phaser sweeps over. */
constexpr double FX_PHASER_SWEEP_OCTAVES = 2.0;

/** Accepted range of the corner frequency of the phaser, in Hz. */
constexpr double FX_PHASER_MIN_HZ = 100.0;
constexpr double FX_PHASER_MAX_HZ = 8000.0;

/**
 * Frequency offsets of the stages of the cascade of the phaser.
 *
 * The stages are spread around the corner frequency, so the notches of the
 * cascade do not fall on top of each other.
 */
constexpr double FX_PHASER_STAGE_OFFSETS[4] = {0.75, 0.875, 1.0, 1.25};

/**
 * Largest block the mixer and the offline renderer process at once.
 *
 * The mixer keeps its per-deck scratch buffers in the object, so the block
 * size is fixed and no allocation ever happens in the audio callback.
 */
constexpr uint32_t MAX_BLOCK_FRAMES = 4096;

// ---------------------------------------------------------------------------
// Platter controls (jog bend and vinyl brake)
//
// The jog bend multiplies the effective playback speed of a deck; it sits
// next to the tempo ratio and does not touch it.  The vinyl brake is a
// deceleration ramp that brings the deck to a stop.
// ---------------------------------------------------------------------------

/** Accepted range of the jog bend (1.0 = the speed of the tempo ratio). */
constexpr float JOG_BEND_MIN = 0.5f;
constexpr float JOG_BEND_MAX = 1.5f;

/** Jog bend the engine starts with (the platter is not touched). */
constexpr float JOG_BEND_DEFAULT = 1.0f;

/** Accepted range of the length of the vinyl brake, in milliseconds. */
constexpr uint32_t BRAKE_MIN_MS = 50;
constexpr uint32_t BRAKE_MAX_MS = 4000;

/**
 * Longest fade-out at the end of the vinyl brake, in milliseconds.
 *
 * The deck fades the signal out at the end of the ramp, so the pause at the
 * end of the brake does not click.  The fade never covers more than a
 * quarter of the ramp.
 */
constexpr uint32_t BRAKE_FADE_MAX_MS = 20;

/** Share of the ramp that the fade-out may cover at most (1 of 4). */
constexpr uint32_t BRAKE_FADE_MAX_SHARE_NUMERATOR = 1;
constexpr uint32_t BRAKE_FADE_MAX_SHARE_DENOMINATOR = 4;

// ---------------------------------------------------------------------------
// Master mix recorder
//
// The recorder captures the master output behind the peak limiter and
// writes it to a WAV file (24 bit PCM, stereo).
// ---------------------------------------------------------------------------

/**
 * Seconds of master output the capture ring buffer holds.
 *
 * The buffer is allocated when the recording starts, before the capture is
 * activated.  Eight seconds absorb a writer thread that falls behind for
 * a moment without losing frames.
 */
constexpr uint32_t RECORDER_RING_SECONDS = 8;

/** Frames the writer thread moves from the ring buffer into the file. */
constexpr uint32_t RECORDER_WRITER_BLOCK_FRAMES = 4096;

/** Channels of a recording: the master output is stereo. */
constexpr int RECORDER_CHANNELS = 2;

} // namespace defaults
} // namespace phairdj
