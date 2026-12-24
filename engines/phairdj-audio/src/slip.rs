// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! slip.rs — The slip mode of a deck.
//!
//! The slip mode keeps a hidden playhead next to the real one.  While it is
//! engaged the hidden playhead advances with the audible material and
//! ignores every jump of the real playhead — a loop wrap, a hot cue or a
//! seek.  Releasing the slip mode (or leaving a loop while it is engaged)
//! snaps the real playhead to the hidden one, so the deck continues where
//! the track would have been.  That is what a slip loop and a beat-roll
//! need.
//!
//! This module holds the C bindings of the slip mode and the safe facade
//! on top of them.  It is the sixth part of the FFI layer of this crate;
//! like `ffi.rs`, `cue.rs`, `fx.rs`, `tempo.rs` and `devices.rs` it
//! contains `unsafe` blocks, and no other module does.

use crate::ffi::PhairdjEngine;
use crate::types::Result;
use crate::{check_deck, Engine};

extern "C" {
    pub fn phairdj_engine_set_slip(engine: *mut PhairdjEngine, deck_index: u32, enabled: bool);

    pub fn phairdj_engine_get_slip(engine: *mut PhairdjEngine, deck_index: u32) -> bool;

    pub fn phairdj_engine_get_slip_frame(engine: *mut PhairdjEngine, deck_index: u32) -> u64;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn set_slip(engine: *mut PhairdjEngine, deck: u32, enabled: bool) {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_slip(engine, deck, enabled) }
}

fn get_slip(engine: *mut PhairdjEngine, deck: u32) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_get_slip(engine, deck) }
}

fn get_slip_frame(engine: *mut PhairdjEngine, deck: u32) -> u64 {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_get_slip_frame(engine, deck) }
}

impl Engine {
    // ----- Slip mode ------------------------------------------------------

    /// Engage or release the slip mode of a deck.
    ///
    /// While the slip mode is engaged the deck keeps a hidden playhead that
    /// advances with the material and ignores the jumps of the real
    /// playhead.  Releasing it — or leaving a loop while it is engaged —
    /// snaps the real playhead to the hidden one.
    ///
    /// The engine applies the change in the audio callback, so it takes
    /// effect within one block.  An invalid deck index is refused with
    /// `BridgeError::InvalidArg`.
    pub fn set_slip(&self, deck: u32, enabled: bool) -> Result<()> {
        check_deck(deck)?;
        set_slip(self.handle, deck, enabled);
        Ok(())
    }

    /// True while the slip mode of the deck is engaged.
    ///
    /// A deck index that does not exist reports `false`.
    pub fn slip_enabled(&self, deck: u32) -> bool {
        if check_deck(deck).is_err() {
            return false;
        }
        get_slip(self.handle, deck)
    }

    /// The hidden playhead of the slip mode of a deck, in output frames.
    ///
    /// A deck index that does not exist reports 0.
    pub fn slip_frame(&self, deck: u32) -> u64 {
        if check_deck(deck).is_err() {
            return 0;
        }
        get_slip_frame(self.handle, deck)
    }
}
