// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/settings_apply.rs — the settings that take effect right away.
//!
//! The audio settings are applied live: when the user writes a new
//! output device, cue device, sample rate or buffer size, the audio
//! streams are opened again with the new configuration and the decks keep
//! their state.  A restart of PhairDJ is not needed any more.
//!
//! The reopening itself lives in the studio (see `dj/reopen.rs`); this
//! module decides whether it is needed and tells the user what it did.

use phairdj_core::config::Settings;

use crate::dj::{stream_settings, ReopenOutcome};

use super::AppState;

/// Take the written settings over and apply what has to be applied.
///
/// The audio streams are opened again when one of their values changed;
/// every other setting is read by the panels and by the studio at the
/// moment it is used.
pub fn apply_saved_settings(state: &mut AppState, settings: Settings) {
    let before = stream_settings(&state.settings);

    state.settings = settings;
    state.resolve_music_root();
    state.last_error = None;

    // The auto gain takes the new settings over: the target loudness
    // of the user decides how loud a track plays from now on.
    state
        .dj
        .set_auto_gain_settings(&state.settings.audio.auto_gain());

    // The fallback tempo takes the new settings over as well: the
    // beat-roll of a deck without an analysed tempo runs with it.
    state
        .dj
        .set_fallback_bpm(state.settings.audio.fallback_bpm());

    // The level meter of the master takes the new settings over too:
    // the floor of the scale, the threshold of the limiter and the
    // times of the meter follow the file without a restart.
    state.dj.set_meter_settings(state.settings.audio.meter());

    let after = stream_settings(&state.settings);

    if before == after {
        state.settings_notice = Some(saved_notice(state, None));
        return;
    }

    let outcome = state.dj.reopen_audio(&state.settings);

    if let Some(error) = outcome.error.as_ref() {
        state.last_error = Some(error.clone());
    }

    state.settings_notice = Some(saved_notice(state, Some(&outcome)));
}

/// Open the audio streams again with the settings of the window.
///
/// The action is the way to the user to apply the audio settings without
/// writing the settings file: it is useful when a device was plugged in
/// while PhairDJ runs.
pub fn apply_audio_settings(state: &mut AppState) {
    let outcome = state.dj.reopen_audio(&state.settings);

    state.last_error = outcome.error.clone();
    state.settings_notice = Some(reopened_notice(state, &outcome));
}

/// The message that tells the user what the save of the settings did.
///
/// The audio settings are applied live, so the message says that the
/// streams were opened again instead of asking for a restart.
fn saved_notice(state: &AppState, outcome: Option<&ReopenOutcome>) -> String {
    let path = state.settings_path.display().to_string();

    let Some(outcome) = outcome else {
        return format!("The settings were saved to {path}.");
    };

    if outcome.engine_ready {
        return format!(
            "The settings were saved to {path}. Applied live on Save: the audio streams run at {} Hz and {} frames.",
            state.dj.sample_rate(),
            state.dj.buffer_size()
        );
    }

    format!(
        "The settings were saved to {path}. The audio streams could not be opened again: {}",
        outcome.error.as_deref().unwrap_or("no audio device")
    )
}

/// The message that tells the user what the manual reopening did.
fn reopened_notice(state: &AppState, outcome: &ReopenOutcome) -> String {
    if outcome.engine_ready {
        return format!(
            "The audio streams were opened again ({} Hz, {} frames).",
            state.dj.sample_rate(),
            state.dj.buffer_size()
        );
    }

    format!(
        "The audio streams could not be opened again: {}",
        outcome.error.as_deref().unwrap_or("no audio device")
    )
}
