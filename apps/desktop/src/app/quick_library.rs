// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! app/quick_library.rs — the persistence of the state of the quick library.
//!
//! The quick library of the studio stands compact at the bottom of the
//! window, so that the decks, the mixer and the library fit into it
//! without a scroll.  A DJ who browses the crates and the tracks opens
//! it; the state of the window is a setting of the user, so that the
//! next start of the application shows the quick library the way it was
//! left.
//!
//! The file is written as a whole, like every other save of the
//! settings: the file of the user is never edited in place, and the
//! write is atomic.

use iced::Task;

use phairdj_core::config::Settings;

use super::{save_settings, AppState, Message};

/// The settings of the window with the state of the quick library.
///
/// The music root of the window is taken over as well, so the file that
/// is written is the file the user expects: the one the "Save" button
/// writes.
pub fn settings_with_quick_library(state: &AppState, expanded: bool) -> Settings {
    let mut settings = state.settings.clone();
    settings.ui.quick_library_expanded = expanded;
    settings.library.music_root = state.music_root_input.trim().to_string();
    settings
}

/// Write the state of the quick library into the settings of the user.
///
/// The settings of the window are updated right away, so the panel shows
/// the state that is active; the file itself is written in the
/// background, so the interface stays responsive.
pub fn persist_quick_library_expanded(state: &mut AppState, expanded: bool) -> Task<Message> {
    state.settings.ui.quick_library_expanded = expanded;

    let settings = settings_with_quick_library(state, expanded);
    let path = state.settings_path.clone();

    Task::perform(
        async move {
            save_settings(&settings, &path)?;
            Ok(Box::new(settings))
        },
        Message::SettingsSaved,
    )
}
