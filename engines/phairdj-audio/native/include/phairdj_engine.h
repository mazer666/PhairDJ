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
   Performance sampler  (pad slots 0 … PHAIRDJ_SAMPLER_SLOT_COUNT - 1)
------------------------------------------------------------------------- */

/** Number of performance sampler pads. */
#define PHAIRDJ_SAMPLER_SLOT_COUNT 4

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
 */PhairdjResult phairdj_engine_analyse_file(const char* file_path,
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
