// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/time_display.rs — the persistence of the mode of the time readout.
//!
//! The mode of the time readout of a deck is a setting of the user: the
//! decks start in the mode the DJ chose last, so a DJ who mixes by the
//! elapsed time does not have to click on every deck after every start.
//!
//! The write goes through the one writer of the settings file (see
//! `app/settings_writer.rs`): the file of the user is written as a
//! whole, like every other save of the settings, and the write is
//! atomic.

use iced::Task;

use phairdj_core::config::Settings;

use super::{settings_writer, AppState, Message};

/// The settings of the window with the mode of the time readout.
pub fn settings_with_time_mode(state: &AppState, remaining: bool) -> Settings {
    let mut settings = settings_writer::snapshot(state);
    settings.ui.time_remaining_mode = remaining;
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

    settings_writer::write_task(settings_writer::request(
        settings,
        state.settings_path.clone(),
    ))
}
