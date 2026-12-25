// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! preview.rs — The library preview of the engine.
//!
//! The preview auditions a track of the library: it plays on the cue bus —
//! the headphones — and on nothing else.  The house output never carries the
//! preview, and neither deck is disturbed by it.
//!
//! Starting the preview decodes the beginning of the file on the calling
//! thread; every other function is a plain atomic operation on the native
//! side and therefore safe to call while the audio callback runs.
//!
//! This module holds the C bindings of the preview and the safe facade on
//! top of them.  It is the ninth place of the FFI layer of this crate;
//! like `ffi.rs`, `cue.rs` and `sampler.rs` it contains `unsafe` blocks, and
//! no other module does.

use crate::ffi::PhairdjEngine;
use crate::types::{self, BridgeError, Result};
use crate::Engine;

use std::ffi::CString;
use std::os::raw::{c_char, c_int};
use std::path::Path;

extern "C" {
    pub fn phairdj_engine_start_preview(
        engine: *mut PhairdjEngine,
        utf8_path: *const c_char,
    ) -> types::PhairdjResult;
    pub fn phairdj_engine_stop_preview(engine: *mut PhairdjEngine);
    pub fn phairdj_engine_is_previewing(engine: *const PhairdjEngine) -> c_int;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn start_preview(engine: *mut PhairdjEngine, path: &std::ffi::CStr) -> types::PhairdjResult {
    // SAFETY: handle non-null; the path is a valid C string for the call.
    unsafe { phairdj_engine_start_preview(engine, path.as_ptr()) }
}

fn stop_preview(engine: *mut PhairdjEngine) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_stop_preview(engine) }
}

fn is_previewing(engine: *const PhairdjEngine) -> bool {
    // SAFETY: handle non-null; the engine is only read.
    unsafe { phairdj_engine_is_previewing(engine) != 0 }
}

impl Engine {
    /// Start the preview of a track of the library.
    ///
    /// The file is decoded to stereo at the sample rate of the engine and the
    /// preview plays on the cue bus — the headphones.  The house output never
    /// carries the preview, and neither deck is disturbed by it.
    ///
    /// Only the beginning of the track is decoded (30 seconds): a preview is
    /// an audition, not a playback.  A preview that is already running is
    /// replaced by the new one.
    ///
    /// The preview follows the fate of the cue bus: it is heard through the
    /// cue output stream, the second output device of the engine.  An engine
    /// without a cue device carries the cue bus in the offline cue render
    /// only.
    ///
    /// The call blocks while the file is decoded; it belongs on a worker
    /// thread, never in the audio callback.
    ///
    /// Returns `Err(BridgeError::Io)` when the file cannot be decoded and
    /// `Err(BridgeError::BadPath)` when the path holds a NUL byte.
    pub fn start_preview(&self, path: &Path) -> Result<()> {
        let path_str = path.to_string_lossy();
        let cpath = CString::new(path_str.as_ref()).map_err(|_| BridgeError::BadPath)?;
        types::check_result(start_preview(self.handle, &cpath))
    }

    /// Stop the preview; the cue bus falls silent at once.
    ///
    /// Stopping while no preview runs is safe.
    pub fn stop_preview(&self) {
        stop_preview(self.handle);
    }

    /// True while the preview plays.
    pub fn is_previewing(&self) -> bool {
        is_previewing(self.handle)
    }
}
