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
//! The write goes through the one writer of the settings file (see
//! `app/settings_writer.rs`): the file of the user is written as a
//! whole, like every other save of the settings, and the write is
//! atomic.  The writer keeps the order of the writes, so that the
//! quick library is not overwritten by an older write of another
//! control.

use iced::Task;

use phairdj_core::config::Settings;

use super::{settings_writer, AppState, Message};

/// The settings of the window with the state of the quick library.
///
/// The music root of the window is taken over as well, so the file that
/// is written is the file the user expects: the one the "Save" button
/// writes.
pub fn settings_with_quick_library(state: &AppState, expanded: bool) -> Settings {
    let mut settings = settings_writer::snapshot(state);
    settings.ui.quick_library_expanded = expanded;
    settings
}

/// Write the state of the quick library into the settings of the user.
///
/// The settings of the window are updated right away, so the panel shows
/// the state that is active; the file itself is written in the
/// background, so the interface stays responsive.
pub fn persist_quick_library_expanded(state: &mut AppState, expanded: bool) -> Task<Message> {
    state.quick_library_expanded = expanded;
    state.settings.ui.quick_library_expanded = expanded;

    let settings = settings_with_quick_library(state, expanded);

    settings_writer::write_task(settings_writer::request(
        settings,
        state.settings_path.clone(),
    ))
}
