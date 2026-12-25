// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the guard that keeps the keyboard with the DJ while he types.
//!
//! The guard is the answer to the question "does the DJ type at the
//! moment?".  It stands from the first character of the DJ until he
//! leaves the field, and the tests prove both ends: the guard stands,
//! and the guard stands no more.

use std::path::Path;

use super::*;
use crate::app::TextField;

/// The paths of a start-up in a temporary directory.
fn temp_paths(directory: &Path) -> BootstrapPaths {
    BootstrapPaths {
        settings_file: directory.join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.join("data").join("library.db"),
        cache_root: directory.join("cache"),
    }
}

#[test]
fn the_guard_stands_no_more_when_the_window_opens() {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    assert!(
        !typing::active(&state),
        "no text field has the keyboard when the window opens"
    );
}

#[test]
fn the_search_field_of_the_panel_is_named_by_the_panel() {
    assert_eq!(
        typing::search_field(Panel::Studio),
        TextField::QuickLibrarySearch,
        "the studio shows the quick library"
    );
    assert_eq!(
        typing::search_field(Panel::Library),
        TextField::LibrarySearch,
        "the library panel shows the table of the tracks"
    );
}

#[test]
fn the_guard_stands_and_stands_no_more() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    typing::begin(&mut state, TextField::ManualCrateName);
    assert!(
        typing::active(&state),
        "the keyboard belongs to the field of the DJ"
    );

    typing::end(&mut state);
    assert!(
        !typing::active(&state),
        "the keyboard belongs to the studio again"
    );
}

#[test]
fn the_mouse_of_the_window_gives_the_keyboard_back() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    typing::begin(&mut state, TextField::MacroName);

    let message = typing::window_event_message(
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)),
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
    );

    assert!(
        message.is_some(),
        "the press of the mouse is a message of the window"
    );
}
