// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/state_debug.rs — the state of the studio as text.
//!
//! The engine has no readable state and its handle is not part of the
//! interface, so the state is printed without it.  The printing lives
//! in its own file, so that the state module of the studio stays
//! readable in one go.

use super::DjState;

impl std::fmt::Debug for DjState {
    /// The state without the engine: the engine has no readable state
    /// and its handle is not part of the interface.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DjState")
            .field("status", &self.status)
            .field("sample_rate", &self.sample_rate)
            .field("buffer_size", &self.buffer_size)
            .field("decks", &self.decks)
            .field("focused_deck", &self.focused_deck)
            .field("mixer", &self.mixer)
            .field("sampler", &self.sampler)
            .field("dispatched", &self.dispatched)
            .field("errors", &self.errors)
            .field("notice", &self.notice)
            .field("underruns", &self.underruns)
            .field("output_device", &self.output_device)
            .field("cue_device", &self.cue_device)
            .field("active_cue_device", &self.active_cue_device)
            .field("has_cue_output", &self.has_cue_output)
            .field("macros", &self.macros)
            .field("recording", &self.recording)
            .finish()
    }
}
