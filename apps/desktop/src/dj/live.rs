// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/live.rs — the live state of the engine.
//!
//! The tick of the studio asks the engine what it does right now: the
//! playhead of the decks, the level meters, the underruns and the timer
//! of the master mix recorder.
//!
//! The reading itself lives in [`super::readback`]: one pass over the
//! engine, one snapshot, one place that applies the truth of the engine
//! to the studio.  This file keeps the entry point of the tick and
//! nothing else, so that the state module of the studio stays readable
//! in one go.

use super::DjState;

impl DjState {
    /// Read the live state of the engine into the decks.
    ///
    /// Called by the tick of the interface; it is the only place where
    /// the playhead and the level meters are refreshed.
    pub fn refresh(&mut self) {
        self.sync_from_engine();
    }
}
