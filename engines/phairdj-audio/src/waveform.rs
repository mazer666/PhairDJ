// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! waveform.rs — The waveform of a file, measured without a deck.
//!
//! The peaks of a track are collected by decoding the file.  The engine can
//! do that for the file that is on a deck (`Engine::compute_waveform`) and
//! for a file the caller names (`Engine::compute_waveform_file`).
//!
//! The second form is what the studio needs: the background worker holds the
//! path of the request it serves, so it measures exactly that file — no deck
//! state is read, and a deck that is loaded again meanwhile cannot change
//! the result.
//!
//! This module holds the C bindings of the path-bound computation and the
//! safe facade on top of them.  Like `ffi.rs`, `cue.rs`, `fx.rs`, `tempo.rs`,
//! `devices.rs` and `slip.rs` it contains `unsafe` blocks, and no other
//! module does.

use std::ffi::CString;
use std::os::raw::{c_char, c_float};
use std::path::Path;

use crate::types::{self, BridgeError, FileWaveform, PhairdjResult, Result, WaveformPeaks};
use crate::Engine;

extern "C" {
    pub fn phairdj_engine_compute_waveform_file(
        file_path: *const c_char,
        num_bins: u32,
        out_min: *mut c_float,
        out_max: *mut c_float,
        out_sample_rate: *mut u32,
    ) -> PhairdjResult;
}

/// Collect the peaks of a file and report its sample rate.
///
/// The path is a valid C string for the duration of the call, and every
/// out-pointer refers to a live local variable.
fn compute_waveform_file(
    path: &std::ffi::CStr,
    num_bins: u32,
    out_min: &mut [c_float],
    out_max: &mut [c_float],
) -> (PhairdjResult, u32) {
    let mut sample_rate = 0u32;
    // SAFETY: the path is a valid C string for the call; both buffers hold
    // `num_bins` samples; the out-pointer refers to a live local variable.
    let result = unsafe {
        phairdj_engine_compute_waveform_file(
            path.as_ptr(),
            num_bins,
            out_min.as_mut_ptr(),
            out_max.as_mut_ptr(),
            &mut sample_rate,
        )
    };
    (result, sample_rate)
}

impl Engine {
    /// Measure the waveform of the file at `path`.
    ///
    /// The file is decoded once and the loudest frame of every bin is kept.
    /// The computation needs neither a deck nor a loaded track, so it always
    /// measures the file the caller names — a deck that is loaded again in
    /// the meantime does not change the result.
    ///
    /// Blocking call — run it on a worker thread, never on the thread that
    /// draws the window and never in the audio callback.
    ///
    /// Returns the peaks and the sample rate of the file.
    pub fn compute_waveform_file(&self, path: &Path, num_bins: u32) -> Result<FileWaveform> {
        if num_bins == 0 {
            return Err(BridgeError::InvalidArg);
        }

        let path_str = path.to_string_lossy();
        let cpath = CString::new(path_str.as_ref()).map_err(|_| BridgeError::BadPath)?;

        let mut peaks_min = vec![0.0f32; num_bins as usize];
        let mut peaks_max = vec![0.0f32; num_bins as usize];

        let (result, sample_rate) =
            compute_waveform_file(&cpath, num_bins, &mut peaks_min, &mut peaks_max);
        types::check_result(result)?;

        Ok(FileWaveform {
            peaks: WaveformPeaks {
                peaks_min,
                peaks_max,
            },
            sample_rate,
        })
    }
}
