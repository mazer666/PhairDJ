// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/auto_gain.rs — the changes of the auto gain in the settings.
//!
//! The settings panel owns the switch and the targets of the auto
//! gain.  This module takes the change over: it writes the new value
//! into the settings of the window and hands it over to the studio, so
//! the decks use the new target right away.
//!
//! The values are written into the settings file when the user saves
//! them; until then they live in the window.

use phairdj_core::config::AUTO_GAIN_PRESETS;

use super::AppState;

/// A change of the auto gain.
#[derive(Debug, Clone)]
pub enum AutoGainChange {
    /// The auto gain was switched on or off.
    Enabled(bool),
    /// Another target loudness was chosen.
    ///
    /// The number is the place of the target in the list of the
    /// presets; a number that names no preset changes nothing.
    Target(usize),
}

/// Take a change of the auto gain over.
///
/// The change is written into the settings of the window and handed
/// over to the studio: the trim of a deck that is loaded right now
/// stays as it is, a track that is loaded next is matched to the new
/// target.
pub(super) fn handle(state: &mut AppState, change: AutoGainChange) {
    match change {
        AutoGainChange::Enabled(enabled) => {
            state.settings.audio.auto_gain_enabled = enabled;
        }
        AutoGainChange::Target(index) => {
            let Some(preset) = AUTO_GAIN_PRESETS.get(index) else {
                return;
            };

            state.settings.audio.auto_gain_target_lufs = preset.target_lufs;
        }
    }

    state
        .dj
        .set_auto_gain_settings(&state.settings.audio.auto_gain());
}
