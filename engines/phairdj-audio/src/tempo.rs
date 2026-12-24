// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! tempo.rs — The key lock (master tempo) of a deck.
//!
//! A deck has two ways to change its playback speed:
//!
//!  - *vinyl-style* (the default): the deck resamples the material, so the
//!    speed and the pitch change together.
//!  - *key lock*: the deck rebuilds the material with a time-stretcher, so
//!    the tempo changes while the musical key stays where it was.
//!
//! This module holds the C bindings of the key lock and the safe facade on
//! top of them.  It is the fourth part of the FFI layer of this crate; like
//! `ffi.rs`, `cue.rs` and `fx.rs` it contains `unsafe` blocks, and no other
//! module does.

use crate::ffi::PhairdjEngine;
use crate::types::{self, Result};
use crate::{check_deck, Engine};

use std::os::raw::c_int;

extern "C" {
    pub fn phairdj_engine_set_key_lock(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        enabled: c_int,
    ) -> types::PhairdjResult;

    pub fn phairdj_engine_is_key_lock(engine: *mut PhairdjEngine, deck_index: u32) -> c_int;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn set_key_lock(engine: *mut PhairdjEngine, deck: u32, enabled: bool) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_key_lock(engine, deck, c_int::from(enabled)) }
}

fn is_key_lock(engine: *mut PhairdjEngine, deck: u32) -> bool {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_is_key_lock(engine, deck) != 0 }
}

impl Engine {
    // ----- Key lock (master tempo) ---------------------------------------

    /// Engage or release the key lock of a deck.
    ///
    /// With the key lock released the deck plays vinyl-style: a tempo
    /// change alters the speed *and* the pitch of the track.  With the key
    /// lock engaged the deck changes the tempo only and preserves the
    /// musical key as far as the time-stretching algorithm permits.
    ///
    /// An invalid deck index is refused with `BridgeError::InvalidArg`.
    pub fn set_key_lock(&self, deck: u32, enabled: bool) -> Result<()> {
        check_deck(deck)?;
        let res = set_key_lock(self.handle, deck, enabled);
        types::check_result(res)
    }

    /// True while the key lock of the deck is engaged.
    ///
    /// An invalid deck index reports `false`.
    pub fn is_key_lock(&self, deck: u32) -> bool {
        if check_deck(deck).is_err() {
            return false;
        }
        is_key_lock(self.handle, deck)
    }
}
