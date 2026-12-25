// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! cue.rs — The cue bus of the engine (AUDIO-009).
//!
//! The cue bus is the second monitor mix of the engine.  It carries the
//! audio of the decks whose cue source is selected, taken before the channel
//! fader, so a deck can be cued while its fader is closed.  The cue blend
//! mixes the cue signal with the master signal, the cue gain scales the
//! result.
//!
//! This module holds the C bindings of the cue bus and the safe facade on
//! top of them.  It is the second half of the FFI layer of this crate; like
//! `ffi.rs`, `fx.rs` and `tempo.rs` it contains `unsafe` blocks, and no
//! other module does.

use crate::ffi::PhairdjEngine;
use crate::types::{self, BridgeError, Result};
use crate::{check_deck, Engine};

use std::os::raw::{c_float, c_int};

extern "C" {
    pub fn phairdj_engine_set_deck_cue(engine: *mut PhairdjEngine, deck_index: u32, enabled: c_int);
    pub fn phairdj_engine_is_deck_cue(engine: *mut PhairdjEngine, deck_index: u32) -> c_int;
    pub fn phairdj_engine_set_cue_mix(engine: *mut PhairdjEngine, value: c_float);
    pub fn phairdj_engine_set_cue_gain(engine: *mut PhairdjEngine, value: c_float);
    pub fn phairdj_engine_set_cue_split(engine: *mut PhairdjEngine, enabled: c_int);
    pub fn phairdj_engine_is_cue_split(engine: *const PhairdjEngine) -> c_int;
    pub fn phairdj_engine_render_cue_block(
        engine: *mut PhairdjEngine,
        interleaved_out: *mut c_float,
        num_frames: u32,
    ) -> types::PhairdjResult;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn set_deck_cue(engine: *mut PhairdjEngine, deck: u32, enabled: bool) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_deck_cue(engine, deck, c_int::from(enabled)) }
}

fn is_deck_cue(engine: *mut PhairdjEngine, deck: u32) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_deck_cue(engine, deck) != 0 }
}

fn set_cue_mix(engine: *mut PhairdjEngine, value: c_float) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_cue_mix(engine, value) }
}

fn set_cue_gain(engine: *mut PhairdjEngine, value: c_float) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_cue_gain(engine, value) }
}

fn set_cue_split(engine: *mut PhairdjEngine, enabled: bool) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_cue_split(engine, c_int::from(enabled)) }
}

fn is_cue_split(engine: *const PhairdjEngine) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_cue_split(engine) != 0 }
}

/// Render `num_frames` interleaved stereo frames of the cue bus into `out`.
///
/// The buffer must hold at least `num_frames * 2` samples; the caller
/// guarantees the length.
fn render_cue_block(
    engine: *mut PhairdjEngine,
    out: &mut [c_float],
    num_frames: u32,
) -> types::PhairdjResult {
    // SAFETY: handle non-null; `out` holds at least num_frames * 2 samples.
    unsafe { phairdj_engine_render_cue_block(engine, out.as_mut_ptr(), num_frames) }
}

impl Engine {
    /// Select or deselect the cue source of a deck.
    ///
    /// A cued deck feeds the cue bus with its pre-fader signal, so the deck
    /// stays audible in the headphones while its channel fader is closed.
    pub fn set_deck_cue(&self, deck: u32, enabled: bool) -> Result<()> {
        check_deck(deck)?;
        set_deck_cue(self.handle, deck, enabled);
        Ok(())
    }

    /// True when the deck feeds the cue bus.
    pub fn is_deck_cue(&self, deck: u32) -> bool {
        if check_deck(deck).is_err() {
            return false;
        }
        is_deck_cue(self.handle, deck)
    }

    /// Set the blend of the cue bus (0.0 = cue only, 1.0 = master only).
    pub fn set_cue_mix(&self, value: f32) {
        set_cue_mix(self.handle, value.clamp(0.0, 1.0))
    }

    /// Set the gain of the cue bus (0.0 = muted, 1.0 = unity).
    pub fn set_cue_gain(&self, value: f32) {
        set_cue_gain(self.handle, value.clamp(0.0, 1.5))
    }

    /// Engage or release the split cue (Wave 19A).
    ///
    /// Released (the default): the cue bus plays the normal blend of the cue
    /// signal and the master signal on both channels.
    ///
    /// Engaged: the left channel carries the cue bus (the cued decks and the
    /// library preview), the right channel carries the master bus.  Both are
    /// folded to mono and scaled with the cue gain; the cue blend is not
    /// used in this mode.
    ///
    /// The switch happens inside the audio callback and costs no allocation
    /// and no lock.
    pub fn set_cue_split(&self, enabled: bool) {
        set_cue_split(self.handle, enabled)
    }

    /// True while the split cue is engaged.
    pub fn is_cue_split(&self) -> bool {
        is_cue_split(self.handle as *const PhairdjEngine)
    }

    /// Render `num_frames` frames of the cue bus.
    ///
    /// The returned buffer is interleaved stereo (`[L, R, L, R, …]`) and has
    /// `num_frames * 2` elements.  The render consumes the deck buffers
    /// exactly like `render_block()` does.
    ///
    /// `num_frames` must not exceed `MAX_RENDER_FRAMES`.
    pub fn render_cue_block(&self, num_frames: u32) -> Result<Vec<f32>> {
        if num_frames == 0 || num_frames > crate::MAX_RENDER_FRAMES {
            return Err(BridgeError::InvalidArg);
        }
        let mut buffer = vec![0.0f32; num_frames as usize * 2];
        self.render_cue_block_into(&mut buffer, num_frames)?;
        Ok(buffer)
    }

    /// Render `num_frames` frames of the cue bus into a caller-owned buffer.
    ///
    /// The buffer must hold at least `num_frames * 2` samples.
    pub fn render_cue_block_into(&self, buffer: &mut [f32], num_frames: u32) -> Result<()> {
        if num_frames == 0 || num_frames > crate::MAX_RENDER_FRAMES {
            return Err(BridgeError::InvalidArg);
        }
        if buffer.len() < num_frames as usize * 2 {
            return Err(BridgeError::InvalidArg);
        }
        let res = render_cue_block(self.handle, buffer, num_frames);
        types::check_result(res)
    }
}
