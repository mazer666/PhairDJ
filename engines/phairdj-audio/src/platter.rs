// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! platter.rs — The jog bend and the vinyl brake of a deck.
//!
//! The jog bend multiplies the effective playback speed of a deck.  It sits
//! next to the tempo ratio and does not touch it: the tempo slider of the
//! user keeps its value while the platter is bent, and the deck plays at
//! the exact speed of the slider again when the hand leaves the platter.
//!
//! The vinyl brake is a deceleration ramp: the deck slows down from its
//! current speed to a stop over a given time and pauses itself when the
//! ramp ends.  The signal fades out at the end of the ramp, so the pause
//! does not click.
//!
//! This module holds the C bindings of the platter controls and the safe
//! facade on top of them.  It is the tenth part of the FFI layer of this
//! crate; like `ffi.rs`, `cue.rs` and `fx.rs` it contains `unsafe` blocks,
//! and no other module does.

use crate::ffi::PhairdjEngine;
use crate::types::{self, Result};
use crate::{check_deck, Engine};

use std::os::raw::c_float;

extern "C" {
    pub fn phairdj_engine_set_jog_bend(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        bend_ratio: c_float,
    ) -> types::PhairdjResult;

    pub fn phairdj_engine_get_jog_bend(engine: *mut PhairdjEngine, deck_index: u32) -> c_float;

    pub fn phairdj_engine_vinyl_brake(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        duration_ms: u32,
    ) -> types::PhairdjResult;

    pub fn phairdj_engine_is_vinyl_braking(engine: *mut PhairdjEngine, deck_index: u32) -> i32;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn set_jog_bend(engine: *mut PhairdjEngine, deck: u32, bend_ratio: f32) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_jog_bend(engine, deck, bend_ratio) }
}

fn get_jog_bend(engine: *mut PhairdjEngine, deck: u32) -> f32 {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_get_jog_bend(engine, deck) }
}

fn vinyl_brake(engine: *mut PhairdjEngine, deck: u32, duration_ms: u32) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_vinyl_brake(engine, deck, duration_ms) }
}

fn is_vinyl_braking(engine: *mut PhairdjEngine, deck: u32) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_vinyl_braking(engine, deck) != 0 }
}

impl Engine {
    // ----- Jog bend ------------------------------------------------------

    /// Set the jog bend of a deck.
    ///
    /// The jog bend multiplies the effective playback speed of the deck:
    /// `1.0` plays at the speed of the tempo ratio, `1.05` plays 5 %
    /// faster, `0.95` plays 5 % slower.  The value is clamped to the range
    /// 0.5 … 1.5 by the engine.
    ///
    /// The tempo ratio of the user is not touched, so the deck returns to
    /// the exact speed of its tempo slider when the bend goes back to 1.0.
    ///
    /// An invalid deck index is refused with `BridgeError::InvalidArg`.
    pub fn set_jog_bend(&self, deck: u32, bend_ratio: f32) -> Result<()> {
        check_deck(deck)?;
        types::check_result(set_jog_bend(self.handle, deck, bend_ratio))
    }

    /// The jog bend of a deck (1.0 = neutral).
    ///
    /// A deck index that does not exist reports 1.0.
    pub fn jog_bend(&self, deck: u32) -> f32 {
        if check_deck(deck).is_err() {
            return 1.0;
        }
        get_jog_bend(self.handle, deck)
    }

    // ----- Vinyl brake ---------------------------------------------------

    /// Start the vinyl brake of a deck.
    ///
    /// The deck decelerates smoothly from its current speed to a stop over
    /// `duration_ms` (clamped to 50 … 4000 ms by the engine) and pauses
    /// itself when the ramp ends.  The ramp is reset afterwards, so the
    /// next play starts at the normal speed again.
    ///
    /// Returns `Err(BridgeError::NotReady)` when the deck does not play:
    /// there is nothing to brake.  An invalid deck index is refused with
    /// `BridgeError::InvalidArg`.
    pub fn vinyl_brake(&self, deck: u32, duration_ms: u32) -> Result<()> {
        check_deck(deck)?;
        types::check_result(vinyl_brake(self.handle, deck, duration_ms))
    }

    /// True while the vinyl brake of the deck runs.
    ///
    /// A deck index that does not exist reports `false`.
    pub fn is_vinyl_braking(&self, deck: u32) -> bool {
        if check_deck(deck).is_err() {
            return false;
        }
        is_vinyl_braking(self.handle, deck)
    }
}
