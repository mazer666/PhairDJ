// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! recorder.rs — The master mix recorder of the engine.
//!
//! The recorder writes the master output of the mixer — the signal behind
//! the peak limiter — into a WAV file (24 bit PCM, stereo).
//!
//! The capture is lock-free: the audio callback copies the master frames
//! into a pre-allocated ring buffer, a writer thread writes the file.  The
//! start and the stop of a recording belong to the control thread and never
//! run in the audio callback.
//!
//! This module holds the C bindings of the recorder and the safe facade on
//! top of them.  It is the eighth place of the FFI layer of this crate;
//! like `ffi.rs`, `cue.rs` and `sampler.rs` it contains `unsafe` blocks,
//! and no other module does.

use crate::ffi::PhairdjEngine;
use crate::types::{self, BridgeError, RecordingStats, Result};
use crate::Engine;

use std::ffi::CString;
use std::os::raw::c_char;
use std::path::Path;

extern "C" {
    pub fn phairdj_engine_start_recording(
        engine: *mut PhairdjEngine,
        path_utf8: *const c_char,
    ) -> i32;
    pub fn phairdj_engine_stop_recording(
        engine: *mut PhairdjEngine,
        out_frames_written: *mut u64,
        out_dropped_frames: *mut u64,
    ) -> i32;
    pub fn phairdj_engine_is_recording(engine: *mut PhairdjEngine) -> bool;
    pub fn phairdj_engine_recorded_frames(engine: *mut PhairdjEngine) -> u64;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn start_recording(engine: *mut PhairdjEngine, path: &std::ffi::CStr) -> i32 {
    // SAFETY: handle non-null; the path is a valid C string for the call.
    unsafe { phairdj_engine_start_recording(engine, path.as_ptr()) }
}

fn stop_recording(
    engine: *mut PhairdjEngine,
    frames_written: &mut u64,
    dropped_frames: &mut u64,
) -> i32 {
    // SAFETY: handle non-null; both out-pointers refer to live locals.
    unsafe {
        phairdj_engine_stop_recording(
            engine,
            frames_written as *mut u64,
            dropped_frames as *mut u64,
        )
    }
}

fn is_recording(engine: *mut PhairdjEngine) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_recording(engine) }
}

fn recorded_frames(engine: *mut PhairdjEngine) -> u64 {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_recorded_frames(engine) }
}

impl Engine {
    /// Start recording the master mix into `path`.
    ///
    /// The file is written as a WAV (24 bit PCM, stereo) at the sample rate
    /// of the engine.  The call belongs to the control thread; the capture
    /// itself is lock-free.
    ///
    /// Returns `Err(BridgeError::NotReady)` when a recording already runs and
    /// `Err(BridgeError::Io)` when the file cannot be opened.
    pub fn start_recording(&self, path: &Path) -> Result<()> {
        let path_str = path.to_string_lossy();
        let cpath = CString::new(path_str.as_ref()).map_err(|_| BridgeError::BadPath)?;
        types::check_code(start_recording(self.handle, &cpath))
    }

    /// Stop the recording, write the remaining frames and close the file.
    ///
    /// The returned statistics report how many frames reached the file and
    /// how many frames the capture had to drop because the writer fell
    /// behind.  Stopping while no recording runs is safe: the statistics
    /// then report zero.
    pub fn stop_recording(&self) -> Result<RecordingStats> {
        let (mut frames_written, mut dropped_frames) = (0u64, 0u64);
        types::check_code(stop_recording(
            self.handle,
            &mut frames_written,
            &mut dropped_frames,
        ))?;
        Ok(RecordingStats {
            frames_written,
            dropped_frames,
            sample_rate: self.sample_rate(),
        })
    }

    /// True while a recording runs.
    pub fn is_recording(&self) -> bool {
        is_recording(self.handle)
    }

    /// Frames of the master output captured since the recording started.
    pub fn recorded_frames(&self) -> u64 {
        recorded_frames(self.handle)
    }
}
