// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! ffi.rs — Raw C bindings to libphairdj_audio.
//!
//! These declarations mirror `native/audio/include/phairdj_engine.h` exactly.
//! They are unsafe by definition and should only be used from `lib.rs`,
//! which wraps them in a safe Rust facade.

#![allow(non_camel_case_types)]
#![allow(non_snake_case)]

use std::os::raw::{c_char, c_float, c_int, c_void};

/// Opaque engine handle — the actual struct lives in the C++ side.
#[repr(C)]
pub struct PhairdjEngine {
    _private: [u8; 0],
}

/// Engine configuration passed to `phairdj_engine_create`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PhairdjEngineConfig {
    pub sample_rate: u32,
    pub buffer_size: u32,
    pub channel_count: u32,
}

/// Result codes returned by fallible engine functions.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // discriminants are read across FFI; suppress lint
pub enum PhairdjResult {
    Ok = 0,
    InvalidArg = 1,
    NotReady = 2,
    Io = 3,
    Internal = 4,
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
    pub fn phairdj_engine_set_master_gain(engine: *mut PhairdjEngine, value: c_float);
    pub fn phairdj_engine_set_stem_gain(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        stem_index: u32,
        value: c_float,
    );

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

// Silence "unused" warnings if c_void is referenced indirectly.
const _: Option<*mut c_void> = None;
