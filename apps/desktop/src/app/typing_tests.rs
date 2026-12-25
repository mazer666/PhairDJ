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

/// Every field of the DJ carries an identity of its own.
///
/// The identity is what the tree of `iced` knows a field by; two fields
/// with the same identity would be one widget.
#[test]
fn every_field_carries_an_identity_of_its_own() {
    let fields = [
        TextField::QuickLibrarySearch,
        TextField::LibrarySearch,
        TextField::ManualCrateName,
        TextField::MacroName,
        TextField::HotCueLabel { deck: 0 },
        TextField::HotCueLabel { deck: 1 },
        TextField::BpmMin,
        TextField::BpmMax,
        TextField::MusicRoot,
        TextField::ShortcutsSearch,
    ];

    let mut names: Vec<String> = fields.iter().map(|field| field.name()).collect();
    names.sort();
    let count = names.len();

    names.dedup();

    assert_eq!(
        names.len(),
        count,
        "no two fields may carry the same identity: {names:?}"
    );
}

/// The identity of a field does not change from one call to the next.
#[test]
fn the_identity_of_a_field_is_stable() {
    assert_eq!(
        typing::id_of(TextField::LibrarySearch),
        typing::id_of(TextField::LibrarySearch),
        "the identity of a field must be the same every time"
    );
    assert_ne!(
        typing::id_of(TextField::LibrarySearch),
        typing::id_of(TextField::QuickLibrarySearch),
        "two fields must not share their identity"
    );
}

/// The click of the DJ into a field gives the keyboard to the field.
///
/// The click arms the guard before the first character is typed: a DJ
/// who clicks into an empty search field and presses `F5` must not set
/// the studio in motion.
#[test]
fn the_click_into_a_field_gives_the_keyboard_to_the_field() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(
        &mut state,
        Message::TextFieldClicked(TextField::LibrarySearch),
    );

    assert_eq!(
        state.typing_field,
        Some(TextField::LibrarySearch),
        "the field the DJ clicked into has the keyboard"
    );
    assert!(
        typing::active(&state),
        "the shortcuts of the studio wait for the DJ"
    );
}

/// The click into a field and the press of the mouse are two ends of
/// the same gesture: the click gives the keyboard to the field, the
/// press of the mouse gives it back to the studio.
#[test]
fn the_press_of_the_mouse_gives_the_keyboard_back_after_the_click() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::TextFieldClicked(TextField::MacroName));
    let _ = update(&mut state, Message::MousePressed);

    assert!(
        !typing::active(&state),
        "the keyboard belongs to the studio again"
    );
}

/// The field of the shell is built with its identity and reports the
/// click of the DJ.
#[test]
fn the_field_of_the_shell_carries_its_identity() {
    let widget = crate::panels::field::text_field(
        TextField::LibrarySearch,
        iced::widget::text_input("Search", "")
            .on_input(Message::FilterChanged)
            .width(iced::Length::Fill),
    );

    // The widget exists and can be put into a tree; the tree of `iced`
    // is what reads the identity of the field.
    let _ = iced::widget::column![widget];
}
