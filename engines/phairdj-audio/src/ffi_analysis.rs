// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! ffi_analysis.rs — Raw C bindings for the analysis part of the engine.
//!
//! These declarations mirror the analysis section of
//! `native/include/phairdj_engine.h` exactly.  They are unsafe by definition
//! and should only be used from the safe modules of this crate, which wrap
//! them in a Rust facade.
//!
//! Every function of this group is blocking: it decodes the material again
//! and must run on a worker thread, never on the UI thread.

use std::os::raw::{c_char, c_float, c_int};

use crate::ffi::PhairdjEngine;
use crate::types::{PhairdjResult, TrackAnalysis};

extern "C" {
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

// ---------------------------------------------------------------------------
// Safe wrappers
//
// Each wrapper mirrors exactly one function of `phairdj_engine.h`; the
// header holds the documentation and the argument contracts.  The
// `// SAFETY:` comments state why the call is sound here.
// ---------------------------------------------------------------------------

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
