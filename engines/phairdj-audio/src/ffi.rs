// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! ffi.rs — Raw C bindings to libphairdj_audio.
//!
//! These declarations mirror `native/include/phairdj_engine.h` exactly.
//! They are unsafe by definition and should only be used from the safe
//! modules of this crate, which wrap them in a Rust facade.
//!
//! The FFI layer of this crate consists of this file, `cue.rs`, `fx.rs`,
//! `tempo.rs`, `devices.rs`, `slip.rs`, `sampler.rs` and `recorder.rs`; the
//! bindings of the cue bus live in `cue.rs`, the bindings of the DJ effects
//! in `fx.rs`, the bindings of the key lock in `tempo.rs`, the bindings of
//! the output devices in `devices.rs`, the bindings of the slip mode in
//! `slip.rs`, the bindings of the sampler in `sampler.rs` and the bindings
//! of the master mix recorder in `recorder.rs`,
//! to keep every file readable.
//! No other module contains `unsafe`.

#![allow(non_camel_case_types)]
#![allow(non_snake_case)]

use std::os::raw::{c_char, c_float, c_int};

use crate::types::{PhairdjEngineConfig, PhairdjResult, TrackAnalysis};

/// Opaque engine handle — the actual struct lives in the C++ side.
#[repr(C)]
pub struct PhairdjEngine {
    _private: [u8; 0],
}

extern "C" {
    // Lifecycle
    pub fn phairdj_engine_create(config: *const PhairdjEngineConfig) -> *mut PhairdjEngine;
    pub fn phairdj_engine_destroy(engine: *mut PhairdjEngine);

    // Track loading
    pub fn phairdj_engine_load(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        file_path: *const c_char,
    ) -> PhairdjResult;

    pub fn phairdj_engine_load_stems(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        path_main: *const c_char,
        path_v: *const c_char,
        path_d: *const c_char,
        path_b: *const c_char,
        path_o: *const c_char,
    ) -> PhairdjResult;

    // Transport
    pub fn phairdj_engine_play(engine: *mut PhairdjEngine, deck_index: u32) -> PhairdjResult;
    pub fn phairdj_engine_pause(engine: *mut PhairdjEngine, deck_index: u32) -> PhairdjResult;
    pub fn phairdj_engine_seek(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        position_frames: u64,
    ) -> PhairdjResult;
    pub fn phairdj_engine_position(engine: *mut PhairdjEngine, deck_index: u32) -> u64;

    // Mixer
    pub fn phairdj_engine_set_fader(engine: *mut PhairdjEngine, deck_index: u32, value: c_float);
    pub fn phairdj_engine_set_crossfader(engine: *mut PhairdjEngine, value: c_float);
    pub fn phairdj_engine_set_crossfader_curve(engine: *mut PhairdjEngine, curve: c_int);
    pub fn phairdj_engine_get_crossfader_curve(engine: *mut PhairdjEngine) -> c_int;
    pub fn phairdj_engine_set_master_gain(engine: *mut PhairdjEngine, value: c_float);
    pub fn phairdj_engine_set_stem_gain(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        stem_index: u32,
        value: c_float,
    );

    // Equaliser
    pub fn phairdj_engine_set_eq(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        band: u32,
        linear_gain: c_float,
    ) -> PhairdjResult;

    pub fn phairdj_engine_set_eq_db(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        band: u32,
        db: c_float,
    ) -> PhairdjResult;

    pub fn phairdj_engine_set_eq_kill(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        band: u32,
        kill: c_int,
    ) -> PhairdjResult;

    // Filter
    pub fn phairdj_engine_set_filter(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        bipolar_value: c_float,
    ) -> PhairdjResult;

    pub fn phairdj_engine_set_filter_resonance(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        q: c_float,
    ) -> PhairdjResult;

    // Smoothing
    pub fn phairdj_engine_set_smoothing_ms(
        engine: *mut PhairdjEngine,
        ms: c_float,
    ) -> PhairdjResult;

    // Channel trim
    pub fn phairdj_engine_set_trim(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        linear_gain: c_float,
    );
    pub fn phairdj_engine_get_trim(engine: *mut PhairdjEngine, deck_index: u32) -> c_float;

    // Panic mute
    pub fn phairdj_engine_set_panic_mute(engine: *mut PhairdjEngine, muted: c_int);
    pub fn phairdj_engine_is_panic_muted(engine: *mut PhairdjEngine) -> c_int;

    // Level meters
    pub fn phairdj_engine_get_deck_levels(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        left: *mut c_float,
        right: *mut c_float,
    ) -> PhairdjResult;

    pub fn phairdj_engine_get_master_levels(
        engine: *mut PhairdjEngine,
        left: *mut c_float,
        right: *mut c_float,
    ) -> PhairdjResult;

    // Cue points
    pub fn phairdj_engine_set_cue(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        slot: u32,
        frame: u64,
    ) -> PhairdjResult;

    pub fn phairdj_engine_clear_cue(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        slot: u32,
    ) -> PhairdjResult;

    pub fn phairdj_engine_jump_to_cue(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        slot: u32,
    ) -> PhairdjResult;

    // Loop region
    pub fn phairdj_engine_set_loop(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        start_frame: u64,
        end_frame: u64,
        enabled: c_int,
    ) -> PhairdjResult;

    pub fn phairdj_engine_clear_loop(engine: *mut PhairdjEngine, deck_index: u32) -> PhairdjResult;

    // Diagnostics and offline rendering
    pub fn phairdj_engine_underrun_count(engine: *mut PhairdjEngine) -> u64;

    pub fn phairdj_engine_render_block(
        engine: *mut PhairdjEngine,
        interleaved_out: *mut c_float,
        num_frames: u32,
    ) -> PhairdjResult;

    // Status queries
    pub fn phairdj_engine_is_playing(engine: *mut PhairdjEngine, deck_index: u32) -> c_int;
    pub fn phairdj_engine_is_loaded(engine: *mut PhairdjEngine, deck_index: u32) -> c_int;
    pub fn phairdj_engine_is_running(engine: *mut PhairdjEngine) -> c_int;

    // BPM analysis
    pub fn phairdj_engine_analyse_bpm(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        samples: *const c_float,
        frame_count: u64,
    ) -> PhairdjResult;
    pub fn phairdj_engine_get_bpm(engine: *mut PhairdjEngine, deck_index: u32) -> c_float;

    // Offline file analysis (needs no engine instance)
    pub fn phairdj_engine_analyse_file(
        file_path: *const c_char,
        out_bpm: *mut c_float,
        out_first_beat_frame: *mut u64,
        out_sample_rate: *mut u32,
        out_total_frames: *mut u64,
        out_reliable: *mut c_int,
        out_integrated_lufs: *mut c_float,
        out_peak_dbfs: *mut c_float,
        out_true_peak_dbfs: *mut c_float,
    ) -> PhairdjResult;
    pub fn phairdj_engine_analyse_file_key(
        file_path: *const c_char,
        key_buf: *mut c_char,
        buf_len: u32,
    ) -> PhairdjResult;

    // Tempo control
    pub fn phairdj_engine_set_tempo_ratio(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        ratio: c_float,
    );
    pub fn phairdj_engine_get_tempo_ratio(engine: *mut PhairdjEngine, deck_index: u32) -> c_float;

    // Waveform analysis
    pub fn phairdj_engine_compute_waveform(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        num_bins: u32,
        out_min: *mut c_float,
        out_max: *mut c_float,
    ) -> PhairdjResult;
    pub fn phairdj_engine_compute_stem_waveforms(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        num_bins: u32,
        out_v: *mut c_float,
        out_d: *mut c_float,
        out_b: *mut c_float,
        out_o: *mut c_float,
    ) -> PhairdjResult;
    pub fn phairdj_engine_total_frames(engine: *mut PhairdjEngine, deck_index: u32) -> u64;
}

// Make `*mut PhairdjEngine` Send + Sync so we can hold it inside Arc<Mutex<>>.
// All C functions are documented as thread-safe at the engine level
// (atomics + internal mutex for non-RT control), so this is sound.
unsafe impl Send for PhairdjEngine {}
unsafe impl Sync for PhairdjEngine {}

// SAFETY: All C functions are thread-safe (atomics + internal mutex on the
// C++ side), so the engine handle may be moved between threads and shared
// behind a lock.
unsafe impl Send for crate::Engine {}
unsafe impl Sync for crate::Engine {}

// ---------------------------------------------------------------------------
// Safe wrappers
//
// Every `unsafe` block of this crate lives in this file, in `cue.rs`,
// in `fx.rs`, in `tempo.rs`, in `devices.rs` and in `slip.rs`.
// The wrappers below encapsulate the raw calls so that the other modules stay
// free of `unsafe` and cannot misuse the C ABI.  Each wrapper mirrors
// exactly one function of `phairdj_engine.h`; the header holds the
// documentation and the argument contracts.  The `// SAFETY:` comments state
// why the call is sound here.
// ---------------------------------------------------------------------------

pub(crate) fn create(config: &PhairdjEngineConfig) -> Option<*mut PhairdjEngine> {
    // SAFETY: `config` is a valid pointer for the call duration.
    let handle = unsafe { phairdj_engine_create(config) };
    if handle.is_null() {
        None
    } else {
        Some(handle)
    }
}

pub(crate) fn destroy(engine: *mut PhairdjEngine) {
    // SAFETY: the handle was produced by `create` and is destroyed once.
    unsafe { phairdj_engine_destroy(engine) }
}

pub(crate) fn load(engine: *mut PhairdjEngine, deck: u32, path: &std::ffi::CStr) -> PhairdjResult {
    // SAFETY: handle non-null; the path is a valid C string for the call.
    unsafe { phairdj_engine_load(engine, deck, path.as_ptr()) }
}

pub(crate) fn load_stems(
    engine: *mut PhairdjEngine,
    deck: u32,
    main: &std::ffi::CStr,
    vocals: &std::ffi::CStr,
    drums: &std::ffi::CStr,
    bass: &std::ffi::CStr,
    other: &std::ffi::CStr,
) -> PhairdjResult {
    // SAFETY: handle non-null; every path is a valid C string for the call.
    unsafe {
        phairdj_engine_load_stems(
            engine,
            deck,
            main.as_ptr(),
            vocals.as_ptr(),
            drums.as_ptr(),
            bass.as_ptr(),
            other.as_ptr(),
        )
    }
}

pub(crate) fn play(engine: *mut PhairdjEngine, deck: u32) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_play(engine, deck) }
}

pub(crate) fn pause(engine: *mut PhairdjEngine, deck: u32) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_pause(engine, deck) }
}

pub(crate) fn seek(engine: *mut PhairdjEngine, deck: u32, position_frames: u64) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_seek(engine, deck, position_frames) }
}

pub(crate) fn position(engine: *mut PhairdjEngine, deck: u32) -> u64 {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_position(engine, deck) }
}

pub(crate) fn set_fader(engine: *mut PhairdjEngine, deck: u32, value: c_float) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_fader(engine, deck, value) }
}

pub(crate) fn set_crossfader(engine: *mut PhairdjEngine, value: c_float) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_crossfader(engine, value) }
}

/// Select the crossfader curve (MIXER-003).
///
/// The curve travels as its numeric code; the enum of the C ABI and the code
/// have the same values.
pub(crate) fn set_crossfader_curve(engine: *mut PhairdjEngine, curve: c_int) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_crossfader_curve(engine, curve) }
}

/// Read the numeric code of the crossfader curve.
pub(crate) fn get_crossfader_curve(engine: *mut PhairdjEngine) -> c_int {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_get_crossfader_curve(engine) }
}

pub(crate) fn set_master_gain(engine: *mut PhairdjEngine, value: c_float) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_master_gain(engine, value) }
}

pub(crate) fn set_stem_gain(engine: *mut PhairdjEngine, deck: u32, stem: u32, value: c_float) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_stem_gain(engine, deck, stem, value) }
}

pub(crate) fn set_eq(
    engine: *mut PhairdjEngine,
    deck: u32,
    band: u32,
    linear_gain: c_float,
) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_eq(engine, deck, band, linear_gain) }
}

pub(crate) fn set_eq_db(
    engine: *mut PhairdjEngine,
    deck: u32,
    band: u32,
    db: c_float,
) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_eq_db(engine, deck, band, db) }
}

pub(crate) fn set_eq_kill(
    engine: *mut PhairdjEngine,
    deck: u32,
    band: u32,
    kill: bool,
) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_eq_kill(engine, deck, band, c_int::from(kill)) }
}

pub(crate) fn set_filter(
    engine: *mut PhairdjEngine,
    deck: u32,
    bipolar_value: c_float,
) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_filter(engine, deck, bipolar_value) }
}

pub(crate) fn set_filter_resonance(
    engine: *mut PhairdjEngine,
    deck: u32,
    q: c_float,
) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_filter_resonance(engine, deck, q) }
}

pub(crate) fn set_smoothing_ms(engine: *mut PhairdjEngine, ms: c_float) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_smoothing_ms(engine, ms) }
}

pub(crate) fn set_trim(engine: *mut PhairdjEngine, deck: u32, linear_gain: c_float) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_trim(engine, deck, linear_gain) }
}

pub(crate) fn get_trim(engine: *mut PhairdjEngine, deck: u32) -> c_float {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_get_trim(engine, deck) }
}

pub(crate) fn set_panic_mute(engine: *mut PhairdjEngine, muted: bool) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_panic_mute(engine, c_int::from(muted)) }
}

pub(crate) fn is_panic_muted(engine: *mut PhairdjEngine) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_panic_muted(engine) != 0 }
}

pub(crate) fn deck_levels(
    engine: *mut PhairdjEngine,
    deck: u32,
) -> (PhairdjResult, c_float, c_float) {
    let mut left = 0.0f32;
    let mut right = 0.0f32;
    // SAFETY: handle non-null; both out-pointers are valid for the call.
    let result = unsafe {
        phairdj_engine_get_deck_levels(
            engine,
            deck,
            &mut left as *mut c_float,
            &mut right as *mut c_float,
        )
    };
    (result, left, right)
}

pub(crate) fn master_levels(engine: *mut PhairdjEngine) -> (PhairdjResult, c_float, c_float) {
    let mut left = 0.0f32;
    let mut right = 0.0f32;
    // SAFETY: handle non-null; both out-pointers are valid for the call.
    let result = unsafe {
        phairdj_engine_get_master_levels(
            engine,
            &mut left as *mut c_float,
            &mut right as *mut c_float,
        )
    };
    (result, left, right)
}

pub(crate) fn set_cue(
    engine: *mut PhairdjEngine,
    deck: u32,
    slot: u32,
    frame: u64,
) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_cue(engine, deck, slot, frame) }
}

pub(crate) fn clear_cue(engine: *mut PhairdjEngine, deck: u32, slot: u32) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_clear_cue(engine, deck, slot) }
}

pub(crate) fn jump_to_cue(engine: *mut PhairdjEngine, deck: u32, slot: u32) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_jump_to_cue(engine, deck, slot) }
}

pub(crate) fn set_loop(
    engine: *mut PhairdjEngine,
    deck: u32,
    start_frame: u64,
    end_frame: u64,
    enabled: bool,
) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_loop(engine, deck, start_frame, end_frame, c_int::from(enabled)) }
}

pub(crate) fn clear_loop(engine: *mut PhairdjEngine, deck: u32) -> PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_clear_loop(engine, deck) }
}

pub(crate) fn underrun_count(engine: *mut PhairdjEngine) -> u64 {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_underrun_count(engine) }
}

/// Render `num_frames` interleaved stereo frames into `out`.
///
/// The buffer must hold at least `num_frames * 2` samples; the caller
/// guarantees the length.
pub(crate) fn render_block(
    engine: *mut PhairdjEngine,
    out: &mut [c_float],
    num_frames: u32,
) -> PhairdjResult {
    // SAFETY: handle non-null; `out` holds at least num_frames * 2 samples.
    unsafe { phairdj_engine_render_block(engine, out.as_mut_ptr(), num_frames) }
}

pub(crate) fn is_playing(engine: *mut PhairdjEngine, deck: u32) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_playing(engine, deck) != 0 }
}

pub(crate) fn is_loaded(engine: *mut PhairdjEngine, deck: u32) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_loaded(engine, deck) != 0 }
}

pub(crate) fn is_running(engine: *mut PhairdjEngine) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_running(engine) != 0 }
}

pub(crate) fn analyse_bpm(
    engine: *mut PhairdjEngine,
    deck: u32,
    samples: &[c_float],
    frame_count: u64,
) -> PhairdjResult {
    // SAFETY: handle non-null; `samples` holds at least frame_count * 2 values.
    unsafe { phairdj_engine_analyse_bpm(engine, deck, samples.as_ptr(), frame_count) }
}

pub(crate) fn get_bpm(engine: *mut PhairdjEngine, deck: u32) -> c_float {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_get_bpm(engine, deck) }
}

pub(crate) fn set_tempo_ratio(engine: *mut PhairdjEngine, deck: u32, ratio: c_float) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_tempo_ratio(engine, deck, ratio) }
}

pub(crate) fn get_tempo_ratio(engine: *mut PhairdjEngine, deck: u32) -> c_float {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_get_tempo_ratio(engine, deck) }
}

pub(crate) fn compute_waveform(
    engine: *mut PhairdjEngine,
    deck: u32,
    num_bins: u32,
    out_min: &mut [c_float],
    out_max: &mut [c_float],
) -> PhairdjResult {
    // SAFETY: handle non-null; both buffers hold `num_bins` samples.
    unsafe {
        phairdj_engine_compute_waveform(
            engine,
            deck,
            num_bins,
            out_min.as_mut_ptr(),
            out_max.as_mut_ptr(),
        )
    }
}

pub(crate) fn compute_stem_waveforms(
    engine: *mut PhairdjEngine,
    deck: u32,
    num_bins: u32,
    out_v: &mut [c_float],
    out_d: &mut [c_float],
    out_b: &mut [c_float],
    out_o: &mut [c_float],
) -> PhairdjResult {
    // SAFETY: handle non-null; every buffer holds `num_bins` samples.
    unsafe {
        phairdj_engine_compute_stem_waveforms(
            engine,
            deck,
            num_bins,
            out_v.as_mut_ptr(),
            out_d.as_mut_ptr(),
            out_b.as_mut_ptr(),
            out_o.as_mut_ptr(),
        )
    }
}

pub(crate) fn total_frames(engine: *mut PhairdjEngine, deck: u32) -> u64 {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_total_frames(engine, deck) }
}

/// Analyse a file offline and return tempo, first beat and stream data.
///
/// The call is blocking; the caller runs it on a worker thread.
pub(crate) fn analyse_file(path: &std::ffi::CStr) -> Result<TrackAnalysis, PhairdjResult> {
    let (mut bpm, mut first_beat, mut rate, mut frames, mut reliable) =
        (0.0f32, 0u64, 0u32, 0u64, 0i32);
    let (mut lufs, mut peak, mut true_peak) = (0.0f32, 0.0f32, 0.0f32);
    // SAFETY: every out-pointer refers to a live local variable and the
    // path is a valid C string for the duration of the call.
    let result = unsafe {
        phairdj_engine_analyse_file(
            path.as_ptr(),
            &mut bpm,
            &mut first_beat,
            &mut rate,
            &mut frames,
            &mut reliable,
            &mut lufs,
            &mut peak,
            &mut true_peak,
        )
    };
    match result {
        PhairdjResult::Ok => Ok(TrackAnalysis {
            bpm,
            first_beat_frame: first_beat,
            sample_rate: rate,
            total_frames: frames,
            reliable: reliable != 0,
            integrated_lufs: Some(lufs),
            peak_dbfs: Some(peak),
            true_peak_dbfs: Some(true_peak),
        }),
        other => Err(other),
    }
}

/// Size of the buffer the key analysis writes into (the longest key name is
/// three characters, the terminator makes four).
const KEY_BUFFER_LEN: u32 = 16;

/// Analyse a file offline and return the name of its musical key.
pub(crate) fn analyse_file_key(path: &std::ffi::CStr) -> Result<String, PhairdjResult> {
    let mut buffer = [0u8; KEY_BUFFER_LEN as usize];
    // SAFETY: the path is a valid C string for the duration of the call and
    // the buffer is alive and writable for the whole call.
    let result = unsafe {
        phairdj_engine_analyse_file_key(
            path.as_ptr(),
            buffer.as_mut_ptr().cast::<c_char>(),
            KEY_BUFFER_LEN,
        )
    };
    match result {
        PhairdjResult::Ok => {
            let text = String::from_utf8_lossy(&buffer);
            Ok(text.trim_end_matches('\0').to_string())
        }
        other => Err(other),
    }
}
