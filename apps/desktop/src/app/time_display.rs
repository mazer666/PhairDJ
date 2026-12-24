// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/time_display.rs — the persistence of the mode of the time readout.
//!
//! The mode of the time readout of a deck is a setting of the user: the
//! decks start in the mode the DJ chose last, so a DJ who mixes by the
//! elapsed time does not have to click on every deck after every start.
//!
//! The file is written as a whole, like every other save of the settings:
//! the file of the user is never edited in place, and the write is atomic.

use iced::Task;

use phairdj_core::config::Settings;

use super::{save_settings, AppState, Message};

/// The settings of the window with the mode of the time readout.
pub fn settings_with_time_mode(state: &AppState, remaining: bool) -> Settings {
    let mut settings = state.settings.clone();
    settings.ui.time_remaining_mode = remaining;
    settings.library.music_root = state.music_root_input.trim().to_string();
    settings
}

/// Write the mode of the time readout into the settings of the user.
///
/// The settings of the window are updated right away, so the panel shows
/// the mode that is active; the file itself is written in the
/// background, so the interface stays responsive.
pub fn persist_time_mode(state: &mut AppState, remaining: bool) -> Task<Message> {
    state.settings.ui.time_remaining_mode = remaining;

    let settings = settings_with_time_mode(state, remaining);
    let path = state.settings_path.clone();

    Task::perform(
        async move {
            save_settings(&settings, &path)?;
            Ok(Box::new(settings))
        },
        Message::SettingsSaved,
    )
}
