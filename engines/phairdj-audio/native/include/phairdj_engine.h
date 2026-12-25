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
 * Rules: no C++ types in this header (no std::, no templates, no references);
 * returned pointers are owned by the caller unless stated otherwise; functions
 * that can fail return PhairdjResult, where PhairdjResult_Ok means success.
 *
 * The ABI is split over a few headers so that every file stays readable.
 * This header stays the single entry point: including it exports exactly the
 * same declarations as before.
 *
 *   phairdj_engine_types.h    — result codes, configuration, enumerations.
 *   phairdj_engine_analysis.h — tempo, key and waveform analysis.
 *   phairdj_engine_sampler.h  — performance sampler and mix recording.
 *   phairdj_engine_preview.h  — the library preview on the cue bus.
 */

#pragma once

#include <stdint.h>
#include <stdbool.h>

#include "phairdj_engine_types.h"
#include "phairdj_engine_analysis.h"
#include "phairdj_engine_sampler.h"
#include "phairdj_engine_preview.h"

#ifdef __cplusplus
extern "C" {
#endif

/* -------------------------------------------------------------------------
   Engine lifecycle
------------------------------------------------------------------------- */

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
   Output devices
------------------------------------------------------------------------- */

/**
 * Create an engine that plays through a specific output device.
 *
 * `output_device_name` selects the device; a null or empty name uses the
 * system default device.  A device that was asked for explicitly and cannot
 * be opened makes the call fail: an engine that silently plays through
 * another device would do the wrong thing.  Without a device name the engine
 * is created even when no output device is available (headless machines);
 * the caller can then check phairdj_engine_is_running().
 */
PhairdjEngine* phairdj_engine_create_with_device(const PhairdjEngineConfig* config,
                                                  const char* output_device_name);

/**
 * Create an engine with an output device and an optional cue device.
 *
 * The cue bus (AUDIO-009) carries the cued decks to the headphones; it
 * plays through `cue_device_name` — a second stream on its own device.  A
 * null or empty name opens no second stream, so the cue bus stays part of
 * the main output.
 */
PhairdjEngine* phairdj_engine_create_with_devices(const PhairdjEngineConfig* config,
                                                  const char* output_device_name,
                                                  const char* cue_device_name);

/** Returns 1 if the cue bus plays through a second output stream, 0 otherwise. */
int phairdj_engine_has_cue_output(PhairdjEngine* engine);

/**
 * Number of output devices the audio backend reports.
 *
 * Only devices that can play audio are counted.  The value is 0 when no
 * audio backend is available.
 */
uint32_t phairdj_engine_output_device_count(void);

/**
 * Write the name of the output device at `index` into `buf`.
 *
 * The name is NUL-terminated.  Returns PhairdjResult_InvalidArg for an
 * index that is out of range, a null buffer or a buffer that is too small.
 */
PhairdjResult phairdj_engine_output_device_name(uint32_t index,
                                                 char*      buf,
                                                 uint32_t   buf_len);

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

/** Load 4 separated stems onto a deck. */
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

/** Set the crossfader curve.  An unknown value is ignored. */
void phairdj_engine_set_crossfader_curve(PhairdjEngine* engine, PhairdjCrossfaderCurve curve);

/** Read the crossfader curve (equal power by default). */
PhairdjCrossfaderCurve phairdj_engine_get_crossfader_curve(PhairdjEngine* engine);

/** Set the gain for an individual stem (0=vocals 1=drums 2=bass 3=other). */
void phairdj_engine_set_stem_gain(PhairdjEngine* engine,
                               uint32_t   deck_index,
                               uint32_t   stem_index,
                               float      value);

/** Set the master output gain (0.0 = mute, 1.0 = unity). */
void phairdj_engine_set_master_gain(PhairdjEngine* engine, float value);

/* -------------------------------------------------------------------------
   Mixer state read-back
   -------------------------------------------------------------------------
   The functions below report the state of the mixer chain of a deck.  They
   read the parameters the engine holds; they take no lock, allocate nothing
   and call no system, so they are safe to call while the engine renders.

   The reported values are the targets of the parameters, not the values of
   the ramps: a parameter that is still moving reports its destination.
------------------------------------------------------------------------- */

/**
 * The state of the mixer chain of one deck.
 *
 * Every gain is a linear gain (1.0 = 0 dB).  The resonance is the Q of the
 * filter sections, the cutoff is the frequency of the filter that is active.
 */
typedef struct PhairdjDeckMixerState {
    float eq_low;            /**< Linear gain of the low band (1.0 = 0 dB). */
    float eq_mid;            /**< Linear gain of the mid band (1.0 = 0 dB). */
    float eq_high;           /**< Linear gain of the high band (1.0 = 0 dB). */
    float trim;              /**< Linear gain of the channel trim (1.0 = 0 dB). */
    float fader;             /**< Gain of the channel fader (0.0 = mute, 1.0 = unity). */
    float filter;            /**< Bipolar filter amount (-1 … +1, 0 = bypass). */
    float filter_resonance;  /**< Resonance (Q) of the filter sections. */
    float filter_cutoff_hz;  /**< Cutoff of the active filter in Hz (0 = bypass). */
    float fx_echo_wet;       /**< Wet mix of the stereo echo (0.0 … 1.0). */
    float fx_reverb_wet;     /**< Wet mix of the stereo reverb (0.0 … 1.0). */
    float fx_flanger_wet;    /**< Wet mix of the stereo flanger (0.0 … 1.0). */
    float fx_phaser_wet;     /**< Wet mix of the stereo phaser (0.0 … 1.0). */
    float fx_mix;            /**< Combined wet mix of the DJ effects (0.0 … 1.0). */
} PhairdjDeckMixerState;

/**
 * Read the state of the mixer chain of a deck.
 *
 * `out_state` receives the parameters the engine holds for the deck.  A
 * killed equaliser band reports a gain of 0.0, because that is the gain the
 * band contributes; a bypassed filter reports a cutoff of 0.0.
 *
 * `fx_mix` is the larger of the wet mixes — a single number for the
 * effect section of the deck.
 *
 * Returns PhairdjResult_InvalidArg for a null handle, a null output pointer
 * or an invalid deck index.  The call takes no lock and allocates nothing, so
 * it is safe to call while the engine renders.
 */
PhairdjResult phairdj_engine_get_deck_mixer_state(PhairdjEngine*          engine,
                                                  uint32_t                deck_index,
                                                  PhairdjDeckMixerState*  out_state);

/**
 * Read the position of the crossfader (0.0 = Deck A, 1.0 = Deck B).
 *
 * The reported position is the effective one: the engine clamps the value to
 * the travel of the crossfader.
 *
 * Returns PhairdjResult_InvalidArg for a null handle or a null output
 * pointer.
 */
PhairdjResult phairdj_engine_get_crossfader(PhairdjEngine* engine, float* out_position);

/* -------------------------------------------------------------------------
   Equaliser, filter and smoothing
------------------------------------------------------------------------- */

/**
 * Set the linear gain of one equaliser band of a deck.
 *
 * band: 0 = low, 1 = mid, 2 = high.  1.0 is unity, 0.0 mutes the band.  The
 * value is clamped to the range the equaliser accepts (+10 dB).
 */
PhairdjResult phairdj_engine_set_eq(PhairdjEngine* engine,
                                     uint32_t   deck_index,
                                     uint32_t   band,
                                     float      linear_gain);

/**
 * Set the gain of one equaliser band in decibels.
 *
 * The range is -40 dB … +10 dB; values outside it are clamped to the
 * nearest end position.
 */
PhairdjResult phairdj_engine_set_eq_db(PhairdjEngine* engine,
                                        uint32_t   deck_index,
                                        uint32_t   band,
                                        float      db);

/**
 * Kill (mute) one equaliser band.  A killed band is fully attenuated;
 * releasing the kill restores the previously set band gain.
 */
PhairdjResult phairdj_engine_set_eq_kill(PhairdjEngine* engine,
                                          uint32_t   deck_index,
                                          uint32_t   band,
                                          int        kill);

/**
 * Set the channel filter of a deck.
 *
 * The value is bipolar: negative values sweep the low-pass down, positive
 * values sweep the high-pass up, 0 bypasses the filter.
 */
PhairdjResult phairdj_engine_set_filter(PhairdjEngine* engine,
                                         uint32_t   deck_index,
                                         float      bipolar_value);

/** Set the resonance (Q) of the filter sections of a deck (0.5 … 10). */
PhairdjResult phairdj_engine_set_filter_resonance(PhairdjEngine* engine,
                                                   uint32_t   deck_index,
                                                   float      q);

/**
 * Set the ramp time of every continuous parameter (fader, equaliser, filter,
 * crossfader, master gain).  Clamped to 0.1 ms … 100 ms; the default is 10 ms.
 */
PhairdjResult phairdj_engine_set_smoothing_ms(PhairdjEngine* engine, float ms);

/* -------------------------------------------------------------------------
   Channel trim  (per deck: linear gain, 1.0 = 0 dB)
------------------------------------------------------------------------- */

/**
 * Set the channel trim of a deck.
 *
 * The trim is the gain of the whole channel; it sits in front of the equaliser,
 * the channel filter and the DJ effects, so it scales the deck output and the
 * pre-fader cue bus alike.  The change is ramped, so it does not click.  Values
 * outside 0.25 … 2.0 are clamped; an invalid deck index is ignored.
 */
void phairdj_engine_set_trim(PhairdjEngine* engine, uint32_t deck_index,
                              float      linear_gain);

/** Return the channel trim of a deck (1.0 = 0 dB). */
float phairdj_engine_get_trim(PhairdjEngine* engine, uint32_t deck_index);

/* -------------------------------------------------------------------------
   DJ effects: stereo echo/delay and Schroeder reverb
------------------------------------------------------------------------- */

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

/* -------------------------------------------------------------------------
   Panic mute
------------------------------------------------------------------------- */

/**
 * Engage or release the panic mute.
 *
 * While engaged the master output is zeroed immediately; releasing it ramps
 * the master gain back up, so neither transition produces a click.
 */
void phairdj_engine_set_panic_mute(PhairdjEngine* engine, int muted);

/** Returns 1 while the panic mute is engaged, 0 otherwise. */
int phairdj_engine_is_panic_muted(PhairdjEngine* engine);

/* -------------------------------------------------------------------------
   Level meters
------------------------------------------------------------------------- */

/**
 * Read the peak level of one deck (after trim, equaliser, filter and fader).
 * Returns PhairdjResult_InvalidArg for a null pointer or an invalid deck.
 */
PhairdjResult phairdj_engine_get_deck_levels(PhairdjEngine* engine,
                                              uint32_t   deck_index,
                                              float*     left,
                                              float*     right);

/** Read the peak level of the master output (after crossfader, master gain,
    limiter and panic mute). */
PhairdjResult phairdj_engine_get_master_levels(PhairdjEngine* engine,
                                                float*     left,
                                                float*     right);

/* -------------------------------------------------------------------------
   Cue points and loop
------------------------------------------------------------------------- */

/**
 * Store a cue point in one of the eight slots of a deck (slot: 0 … 7).
 * Returns PhairdjResult_InvalidArg for an invalid deck index or slot.
 */
PhairdjResult phairdj_engine_set_cue(PhairdjEngine* engine,
                                     uint32_t   deck_index,
                                     uint32_t   slot,
                                     uint64_t   frame);

/** Remove the cue point stored in a slot. */
PhairdjResult phairdj_engine_clear_cue(PhairdjEngine* engine,
                                        uint32_t   deck_index,
                                        uint32_t   slot);

/**
 * Jump to the cue point stored in a slot.
 * Returns PhairdjResult_NotReady when the slot holds no cue point.
 */
PhairdjResult phairdj_engine_jump_to_cue(PhairdjEngine* engine,
                                          uint32_t   deck_index,
                                          uint32_t   slot);

/**
 * Set the loop region of a deck.
 *
 * The region is given in output frames.  A region whose end is not after
 * its start is refused with PhairdjResult_InvalidArg.
 */
PhairdjResult phairdj_engine_set_loop(PhairdjEngine* engine,
                                       uint32_t   deck_index,
                                       uint64_t   start_frame,
                                       uint64_t   end_frame,
                                       int        enabled);

/** Remove the loop region of a deck. */
PhairdjResult phairdj_engine_clear_loop(PhairdjEngine* engine,
                                         uint32_t   deck_index);

/**
 * Read the loop region of a deck.
 *
 * Returns true when the deck currently holds an active loop region and
 * writes the in-point and the out-point into `out_start` and `out_end`.
 * The values are read from atomics without a lock, so the call is safe to
 * make while the audio callback is running.
 *
 * Returns false when no loop is active on the deck, when the deck index
 * does not exist or when an output pointer is null.  The output pointers
 * are then left untouched.
 */
bool phairdj_engine_get_loop(PhairdjEngine* engine,
                             uint32_t   deck_index,
                             uint64_t*  out_start,
                             uint64_t*  out_end);

/* -------------------------------------------------------------------------
   Slip mode  (slip loop and beat-roll)
------------------------------------------------------------------------- */

/**
 * Engage or release the slip mode of a deck.
 *
 * The slip mode keeps a hidden playhead that advances with the material and
 * ignores the jumps of the real playhead (a loop wrap, a hot cue, a seek).
 * Releasing it — or leaving a loop while it is engaged — snaps the real
 * playhead to the hidden one.  An invalid deck index is ignored.
 */
void phairdj_engine_set_slip(PhairdjEngine* engine, uint32_t deck_index, bool enabled);

/** Returns 1 while the slip mode of the deck is engaged, 0 otherwise. */
bool phairdj_engine_get_slip(PhairdjEngine* engine, uint32_t deck_index);

/** The hidden playhead of the slip mode in frames (0 for an invalid deck). */
uint64_t phairdj_engine_get_slip_frame(PhairdjEngine* engine, uint32_t deck_index);

/* -------------------------------------------------------------------------
   Cue bus  (AUDIO-009)
------------------------------------------------------------------------- */

/**
 * Select or deselect the cue source of a deck.
 *
 * A cued deck feeds the cue bus with its pre-fader signal.  An invalid deck
 * index is ignored.
 */
void phairdj_engine_set_deck_cue(PhairdjEngine* engine, uint32_t deck_index, int enabled);

/** Returns 1 if the deck feeds the cue bus, 0 otherwise. */
int phairdj_engine_is_deck_cue(PhairdjEngine* engine, uint32_t deck_index);

/**
 * Set the blend of the cue bus: 0.0 = the cue signal only, 1.0 = the master
 * signal only, values in between mix the two.  Clamped to 0.0 … 1.0.
 */
void phairdj_engine_set_cue_mix(PhairdjEngine* engine, float value);

/**
 * Set the gain of the cue bus (0.0 = muted, 1.0 = unity).
 * Clamped to 0.0 … 1.5.
 */
void phairdj_engine_set_cue_gain(PhairdjEngine* engine, float value);

/**
 * Render `num_frames` frames of the cue bus into `interleaved_out`
 * (interleaved stereo float).
 *
 * The render consumes the deck buffers exactly like
 * phairdj_engine_render_block does, and it reflects the real engine state.
 * `num_frames` must not exceed PHAIRDJ_MAX_RENDER_FRAMES.
 */
PhairdjResult phairdj_engine_render_cue_block(PhairdjEngine* engine,
                                          float*     interleaved_out,
                                          uint32_t   num_frames);

/* -------------------------------------------------------------------------
   Diagnostics and offline rendering
------------------------------------------------------------------------- */

/**
 * Number of times a deck could not deliver the requested audio because its
 * buffer ran dry while playing.  The value is the sum over both decks.
 */
uint64_t phairdj_engine_underrun_count(PhairdjEngine* engine);

/**
 * Render `num_frames` frames of the master output into `interleaved_out`
 * (interleaved stereo float).
 *
 * The render uses the same chain as the realtime callback and consumes the
 * deck buffers, so it reflects the real engine state.  `num_frames` must
 * not exceed PHAIRDJ_MAX_RENDER_FRAMES.
 */
PhairdjResult phairdj_engine_render_block(PhairdjEngine* engine,
                                          float*     interleaved_out,
                                          uint32_t   num_frames);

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
   Tempo control  (vinyl-style: changes speed and pitch together)
------------------------------------------------------------------------- */

/**
 * Set the playback speed ratio for a deck.
 *
 * 1.0 = original speed.  1.05 = 5 % faster.  0.95 = 5 % slower.  Clamped
 * internally to [0.5, 2.0].  Realtime-safe.
 */
void phairdj_engine_set_tempo_ratio(PhairdjEngine* engine,
                                 uint32_t   deck_index,
                                 float      ratio);

/**
 * Return the current tempo ratio for a deck (default 1.0).
 */
float phairdj_engine_get_tempo_ratio(PhairdjEngine* engine, uint32_t deck_index);

/* -------------------------------------------------------------------------
   Key lock / master tempo  (DECK-006)
------------------------------------------------------------------------- */

/**
 * Engage or release the key lock of a deck.
 *
 * With the key lock released a tempo change alters the speed *and* the
 * pitch of the track (vinyl-style).  With the key lock engaged the deck
 * changes the tempo only: the musical key is preserved as far as the
 * time-stretching algorithm permits.
 *
 * Returns PhairdjResult_InvalidArg for a null handle or an invalid deck
 * index.  Realtime-safe.
 */
PhairdjResult phairdj_engine_set_key_lock(PhairdjEngine* engine,
                                           uint32_t   deck_index,
                                           int        enabled);

/**
 * Returns 1 while the key lock of the deck is engaged, 0 otherwise.
 *
 * A null handle or an invalid deck index returns 0.
 */
int phairdj_engine_is_key_lock(PhairdjEngine* engine, uint32_t deck_index);

#ifdef __cplusplus
} /* extern "C" */
#endif
