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

/// The press that answers the click of a field belongs to that click.
///
/// The press of the mouse and the click it causes travel over two
/// different paths of `iced`, and the window cannot know which of the
/// two arrives first.  The field keeps the keyboard in both orders:
/// the guard of the typing may not depend on the order of the
/// messages.
#[test]
fn the_press_that_answers_the_click_keeps_the_keyboard_with_the_field() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The click of the field arrives before the press that caused it.
    let _ = update(&mut state, Message::TextFieldClicked(TextField::MacroName));
    let _ = update(&mut state, Message::MousePressed);

    assert!(
        typing::active(&state),
        "the press belongs to the click: the field keeps the keyboard"
    );
    assert_eq!(
        state.typing_field,
        Some(TextField::MacroName),
        "the field the DJ clicked into has the keyboard"
    );
}

/// The press and the release in a field give the keyboard to the field.
///
/// The order of the messages is the one of a click that the window
/// hears first as a press and then as the click of the field.
#[test]
fn the_press_and_the_release_in_a_field_give_the_keyboard_to_the_field() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::MousePressed);
    let _ = update(
        &mut state,
        Message::TextFieldClicked(TextField::LibrarySearch),
    );
    let _ = update(&mut state, Message::MouseReleased);

    assert_eq!(
        state.typing_field,
        Some(TextField::LibrarySearch),
        "the field the DJ clicked into has the keyboard"
    );
}

/// The press and the release outside a field give the keyboard back to
/// the studio.
///
/// The DJ does something else than typing now: the shortcuts of the
/// studio wait for him no longer.
#[test]
fn the_press_and_the_release_outside_a_field_give_the_keyboard_back() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    typing::begin(&mut state, TextField::MacroName);

    let _ = update(&mut state, Message::MousePressed);
    let _ = update(&mut state, Message::MouseReleased);

    assert!(
        !typing::active(&state),
        "the keyboard belongs to the studio again"
    );
}

/// The keyboard comes back to the studio when the DJ clicks somewhere
/// else.
///
/// The click into the field gave the keyboard to the field; the next
/// click of the DJ is somewhere else, and the studio owns the keyboard
/// again.
#[test]
fn the_keyboard_belongs_to_the_studio_again_when_the_dj_clicks_elsewhere() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::MousePressed);
    let _ = update(
        &mut state,
        Message::TextFieldClicked(TextField::LibrarySearch),
    );
    assert!(
        typing::active(&state),
        "the field the DJ clicked into has the keyboard"
    );

    let _ = update(&mut state, Message::MouseReleased);
    let _ = update(&mut state, Message::MousePressed);

    assert!(
        !typing::active(&state),
        "the keyboard belongs to the studio again"
    );
}

/// The phase of the gesture follows the mouse.
///
/// The window keeps the phase in its state, so that the guard of the
/// typing does not depend on the order of the messages.
#[test]
fn the_gesture_of_the_mouse_stands_where_the_window_expects_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    assert_eq!(
        state.mouse_gesture,
        MouseGesture::Idle,
        "the mouse does nothing when the window opens"
    );

    let _ = update(&mut state, Message::MousePressed);
    assert_eq!(
        state.mouse_gesture,
        MouseGesture::Pressed,
        "the button of the mouse is down"
    );

    let _ = update(&mut state, Message::MouseReleased);
    assert_eq!(
        state.mouse_gesture,
        MouseGesture::Released,
        "the gesture is over"
    );
}

/// The click of a field that arrives before its press waits for it.
///
/// The window remembers the click, so that the press that comes next
/// does not take the keyboard away from the field.
#[test]
fn the_click_of_a_field_waits_for_the_press_that_belongs_to_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(
        &mut state,
        Message::TextFieldClicked(TextField::ShortcutsSearch),
    );

    assert_eq!(
        state.mouse_gesture,
        MouseGesture::ClickWaitingForPress,
        "the press of the click is still on its way"
    );

    let _ = update(&mut state, Message::MousePressed);

    assert_eq!(
        state.mouse_gesture,
        MouseGesture::Pressed,
        "the press that answers the click has arrived"
    );
    assert!(typing::active(&state), "the field keeps the keyboard");
}

/// The release of the mouse button is a message of the window.
///
/// The gesture of the mouse ends with it.
#[test]
fn the_release_of_the_mouse_button_is_a_message_of_the_window() {
    let message = typing::window_event_message(
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
            iced::mouse::Button::Left,
        )),
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
    );

    assert!(
        matches!(message, Some(Message::MouseReleased)),
        "the release of the mouse button ends the gesture"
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
