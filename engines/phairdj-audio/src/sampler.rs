// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! sampler.rs — The performance sampler of the engine (SAMPLER-001).
//!
//! The sampler holds four stereo sample pads.  A pad is loaded with a short
//! audio file and triggered on demand — a sound effect, a loop of a phrase,
//! a vocal chop.  The pads are mixed into the master bus before the peak
//! limiter, so a sampler hit never clips the master output.
//!
//! Loading decodes the file on the calling thread; every other function is
//! a plain atomic operation on the native side and therefore safe to call
//! while the audio callback runs.
//!
//! This module holds the C bindings of the sampler and the safe facade on
//! top of them.  It is the seventh place of the FFI layer of this crate;
//! like `ffi.rs`, `cue.rs` and `fx.rs` it contains `unsafe` blocks, and no
//! other module does.

use crate::ffi::PhairdjEngine;
use crate::types::{self, BridgeError, Result, SAMPLER_SLOT_COUNT};
use crate::Engine;

use std::ffi::CString;
use std::os::raw::{c_char, c_float, c_int};
use std::path::Path;

extern "C" {
    pub fn phairdj_engine_load_sample(
        engine: *mut PhairdjEngine,
        slot: u32,
        file_path: *const c_char,
    ) -> types::PhairdjResult;
    pub fn phairdj_engine_trigger_sample(
        engine: *mut PhairdjEngine,
        slot: u32,
    ) -> types::PhairdjResult;
    pub fn phairdj_engine_stop_sample(
        engine: *mut PhairdjEngine,
        slot: u32,
    ) -> types::PhairdjResult;
    pub fn phairdj_engine_set_sample_gain(
        engine: *mut PhairdjEngine,
        slot: u32,
        linear_gain: c_float,
    ) -> types::PhairdjResult;
    pub fn phairdj_engine_set_sample_loop(
        engine: *mut PhairdjEngine,
        slot: u32,
        loop_enabled: c_int,
    ) -> types::PhairdjResult;
    pub fn phairdj_engine_is_sample_playing(engine: *mut PhairdjEngine, slot: u32) -> c_int;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn load_sample(
    engine: *mut PhairdjEngine,
    slot: u32,
    path: &std::ffi::CStr,
) -> types::PhairdjResult {
    // SAFETY: handle non-null; the path is a valid C string for the call.
    unsafe { phairdj_engine_load_sample(engine, slot, path.as_ptr()) }
}

fn trigger_sample(engine: *mut PhairdjEngine, slot: u32) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_trigger_sample(engine, slot) }
}

fn stop_sample(engine: *mut PhairdjEngine, slot: u32) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_stop_sample(engine, slot) }
}

fn set_sample_gain(engine: *mut PhairdjEngine, slot: u32, gain: c_float) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_sample_gain(engine, slot, gain) }
}

fn set_sample_loop(engine: *mut PhairdjEngine, slot: u32, enabled: bool) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_sample_loop(engine, slot, c_int::from(enabled)) }
}

fn is_sample_playing(engine: *mut PhairdjEngine, slot: u32) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_sample_playing(engine, slot) != 0 }
}

/// Check that `slot` addresses one of the sampler pads.
fn check_slot(slot: u32) -> Result<()> {
    if slot >= SAMPLER_SLOT_COUNT {
        return Err(BridgeError::InvalidArg);
    }
    Ok(())
}

impl Engine {
    /// Load an audio file into a sampler pad.
    ///
    /// The file is decoded to stereo at the sample rate of the engine.  The
    /// call blocks and belongs on a worker thread, never in the audio
    /// callback.
    pub fn load_sample(&self, slot: u32, path: &Path) -> Result<()> {
        check_slot(slot)?;
        let path_str = path.to_string_lossy();
        let cpath = CString::new(path_str.as_ref()).map_err(|_| BridgeError::BadPath)?;
        // SAFETY: handle non-null; the path is a valid C string for the call.
        types::check_result(load_sample(self.handle, slot, &cpath))
    }

    /// Trigger a sampler pad: it plays the sample from the beginning.
    ///
    /// Returns `Err(BridgeError::NotReady)` when the pad holds no sample.
    pub fn trigger_sample(&self, slot: u32) -> Result<()> {
        check_slot(slot)?;
        types::check_result(trigger_sample(self.handle, slot))
    }

    /// Stop a sampler pad.
    pub fn stop_sample(&self, slot: u32) -> Result<()> {
        check_slot(slot)?;
        types::check_result(stop_sample(self.handle, slot))
    }

    /// Set the linear gain of a sampler pad.
    ///
    /// The value is clamped to 0.0 … 2.0 in the native layer; 1.0 is unity.
    pub fn set_sample_gain(&self, slot: u32, gain: f32) -> Result<()> {
        check_slot(slot)?;
        types::check_result(set_sample_gain(self.handle, slot, gain))
    }

    /// Enable or disable the loop of a sampler pad.
    ///
    /// A looping pad returns to the beginning of its sample when the sample
    /// ends; a one-shot pad stops there.
    pub fn set_sample_loop(&self, slot: u32, loop_enabled: bool) -> Result<()> {
        check_slot(slot)?;
        types::check_result(set_sample_loop(self.handle, slot, loop_enabled))
    }

    /// True while the sampler pad plays.
    ///
    /// An invalid slot is never playing.
    pub fn is_sample_playing(&self, slot: u32) -> bool {
        if check_slot(slot).is_err() {
            return false;
        }
        is_sample_playing(self.handle, slot)
    }
}
