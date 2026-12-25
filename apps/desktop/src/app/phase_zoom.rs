// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/phase_zoom.rs — the persistence of the zoom of the phase strip.
//!
//! The zoom of the phase waveform strip is a setting of the user: the
//! strip starts in the level the DJ chose last, so a DJ who reads the
//! transient close up does not have to zoom on every start.
//!
//! The factor lives in the state of the studio (the strip is a fact of
//! the session); the setting lives in the file of the user.  This module
//! carries the factor from the one into the other.
//!
//! The file is written as a whole, like every other save of the settings:
//! the file of the user is never edited in place, and the write is atomic.

use iced::Task;

use phairdj_core::config::Settings;

use super::{save_settings, AppState, Message};

/// The settings of the window with the zoom of the phase strip.
///
/// The music root of the window is taken over as well, so the file that
/// is written is the file the user expects: the one the "Save" button
/// writes.
pub fn settings_with_zoom(state: &AppState, zoom_factor: f32) -> Settings {
    let mut settings = state.settings.clone();
    settings.ui.phase_zoom_factor = zoom_factor;
    settings.library.music_root = state.music_root_input.trim().to_string();
    settings
}

/// Write the zoom of the phase strip into the settings of the user.
///
/// The settings of the window are updated right away, so the panel shows
/// the level that is active; the file itself is written in the
/// background, so the interface stays responsive.
pub fn persist_zoom(state: &mut AppState, zoom_factor: f32) -> Task<Message> {
    state.settings.ui.phase_zoom_factor = zoom_factor;

    let settings = settings_with_zoom(state, zoom_factor);
    let path = state.settings_path.clone();

    Task::perform(
        async move {
            save_settings(&settings, &path)?;
            Ok(Box::new(settings))
        },
        Message::SettingsSaved,
    )
}

/// Write the zoom of the phase strip into the settings, if it changed.
///
/// The factor is compared with the one the studio had before the change:
/// a zoom that did not move the strip does not touch the file of the
/// user.
pub fn persist_changed_zoom(state: &mut AppState, factor_before: f32) -> Task<Message> {
    let factor_after = state.dj.phase_zoom_factor();

    if factor_after == factor_before {
        return Task::none();
    }

    persist_zoom(state, factor_after)
}
