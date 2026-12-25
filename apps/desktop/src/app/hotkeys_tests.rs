// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the shortcuts of the studio.
//!
//! They live in their own file so that the module of the application
//! stays readable; the shortcuts are a mapping of keys to messages of
//! the studio, and the mapping is proven here.
//!
//! The tests prove the guard of the typing as well: a DJ who types in
//! a text field must not set the studio in motion by accident, and the
//! studio must answer again as soon as he leaves the field.

use std::path::Path;

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::Intent;

use super::*;
use crate::dj::{DjMessage, DECK_A};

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

/// The action a key press stands for, read from the map of the window.
fn intent_of(state: &AppState, key: Key, modifiers: Modifiers) -> Option<Intent> {
    state.keymap.resolve(key, modifiers)
}

/// The window answers a key press.
fn press(state: &mut AppState, key: Key, modifiers: Modifiers) {
    let _ = update(state, Message::KeyPressed(key, modifiers));
}

/// The escape key.
fn escape(state: &mut AppState) {
    press(state, Key::Named(Named::Escape), Modifiers::default());
}

/// The play key of deck A.
fn play_deck_a(state: &mut AppState) {
    press(state, Key::Named(Named::F1), Modifiers::default());
}

#[test]
fn the_tab_key_moves_the_focus_to_the_other_deck() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    assert_eq!(
        intent_of(&state, Key::Named(Named::Tab), Modifiers::default()),
        Some(Intent::ToggleFocusedDeck),
        "Tab is a shortcut"
    );

    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::Tab), Modifiers::default()),
    );

    assert_eq!(state.dj.focused_deck(), 1, "the focus moved to deck B");
}

#[test]
fn the_tab_key_moves_the_focus_of_the_studio() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    assert_eq!(state.dj.focused_deck(), 0, "the focus starts on deck A");

    let _ = update(&mut state, Message::Hotkey(Intent::ToggleFocusedDeck));

    assert_eq!(state.dj.focused_deck(), 1, "the focus moved to deck B");
}

#[test]
fn a_key_the_map_does_not_bind_does_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    assert!(
        intent_of(&state, Key::Character("q".into()), Modifiers::default()).is_none(),
        "a character key must not trigger an action of the studio"
    );
}

#[test]
fn the_escape_key_releases_the_panic_mute() {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    let intent = intent_of(&state, Key::Named(Named::Escape), Modifiers::default())
        .expect("Escape is a shortcut");

    assert_eq!(intent, Intent::TogglePanicMute);
    assert!(matches!(
        crate::app::keymap::intent_message(Intent::TogglePanicMute),
        Some(DjMessage::TogglePanicMute)
    ));
}

#[test]
fn the_shortcuts_wait_while_the_search_field_of_the_reference_has_the_keyboard() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The DJ types in the search field of the reference: the keys are
    // his and not the studio's.
    let _ = update(
        &mut state,
        Message::ShortcutsSearchChanged("deck".to_string()),
    );

    assert_eq!(
        state.typing_field,
        Some(TextField::ShortcutsSearch),
        "the keyboard belongs to the search field"
    );

    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::Escape), Modifiers::default()),
    );

    assert!(
        !state.dj.mixer().panic_mute,
        "the panic mute must not fire while the DJ types in the search field"
    );
}

#[test]
fn the_shortcuts_wait_while_the_search_field_of_the_quick_library_has_the_keyboard() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The DJ types in the search field of the quick library.
    let _ = update(&mut state, Message::FilterChanged("techno".to_string()));

    assert_eq!(
        state.typing_field,
        Some(TextField::QuickLibrarySearch),
        "the keyboard belongs to the search field of the quick library"
    );

    play_deck_a(&mut state);

    assert!(
        !state.dj.deck(DECK_A).playing,
        "the play of deck A must not fire while the DJ types"
    );

    // The DJ leaves the field with the escape key: the studio answers
    // the keys again.
    escape(&mut state);
    play_deck_a(&mut state);

    assert!(
        state.dj.deck(DECK_A).playing,
        "the studio must answer again as soon as the DJ leaves the field"
    );
}

#[test]
fn the_shortcuts_wait_while_the_search_field_of_the_library_panel_has_the_keyboard() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The panel of the library shows the table of the tracks.
    let _ = update(&mut state, Message::SelectPanel(Panel::Library));

    let _ = update(&mut state, Message::FilterChanged("techno".to_string()));

    assert_eq!(
        state.typing_field,
        Some(TextField::LibrarySearch),
        "the keyboard belongs to the search field of the library panel"
    );

    play_deck_a(&mut state);

    assert!(
        !state.dj.deck(DECK_A).playing,
        "the play of deck A must not fire while the DJ types"
    );
}

#[test]
fn the_shortcuts_wait_while_the_name_of_a_manual_crate_is_typed() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The DJ types the name of a new manual crate.
    let _ = update(
        &mut state,
        Message::ManualCrateNameChanged("party".to_string()),
    );

    assert_eq!(
        state.typing_field,
        Some(TextField::ManualCrateName),
        "the keyboard belongs to the field of the name"
    );

    play_deck_a(&mut state);

    assert!(
        !state.dj.deck(DECK_A).playing,
        "the play of deck A must not fire while the DJ types the name"
    );

    escape(&mut state);
    play_deck_a(&mut state);

    assert!(
        state.dj.deck(DECK_A).playing,
        "the studio must answer again as soon as the DJ leaves the field"
    );
}

#[test]
fn the_shortcuts_wait_while_the_name_of_a_macro_is_typed() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The DJ types the name of a macro in the studio.
    let _ = update(
        &mut state,
        Message::Dj(DjMessage::MacroNameChanged("filter sweep".to_string())),
    );

    assert_eq!(
        state.typing_field,
        Some(TextField::MacroName),
        "the keyboard belongs to the field of the name"
    );

    play_deck_a(&mut state);

    assert!(
        !state.dj.deck(DECK_A).playing,
        "the play of deck A must not fire while the DJ types the name"
    );

    escape(&mut state);
    play_deck_a(&mut state);

    assert!(
        state.dj.deck(DECK_A).playing,
        "the studio must answer again as soon as the DJ leaves the field"
    );
}

#[test]
fn the_shortcuts_wait_while_a_hot_cue_is_renamed() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The DJ renames a hot cue of deck A.
    let _ = update(
        &mut state,
        Message::Dj(DjMessage::HotCueLabelChanged {
            deck: 0,
            text: "drop".to_string(),
        }),
    );

    assert_eq!(
        state.typing_field,
        Some(TextField::HotCueLabel { deck: 0 }),
        "the keyboard belongs to the field of the name of the pad"
    );

    play_deck_a(&mut state);

    assert!(
        !state.dj.deck(DECK_A).playing,
        "the play of deck A must not fire while the DJ renames a hot cue"
    );

    escape(&mut state);
    play_deck_a(&mut state);

    assert!(
        state.dj.deck(DECK_A).playing,
        "the studio must answer again as soon as the DJ leaves the field"
    );
}

#[test]
fn the_bounds_of_the_tempo_and_the_music_folder_keep_the_keyboard_too() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::BpmMinChanged("120".to_string()));
    assert_eq!(
        state.typing_field,
        Some(TextField::BpmMin),
        "the keyboard belongs to the lower bound of the tempo"
    );

    let _ = update(&mut state, Message::BpmMaxChanged("140".to_string()));
    assert_eq!(
        state.typing_field,
        Some(TextField::BpmMax),
        "the keyboard belongs to the upper bound of the tempo"
    );

    let _ = update(
        &mut state,
        Message::MusicRootChanged("/tmp/music".to_string()),
    );
    assert_eq!(
        state.typing_field,
        Some(TextField::MusicRoot),
        "the keyboard belongs to the editor of the music folder"
    );

    play_deck_a(&mut state);

    assert!(
        !state.dj.deck(DECK_A).playing,
        "the play of deck A must not fire while the DJ types"
    );
}

#[test]
fn a_panel_that_is_changed_gives_the_keyboard_back() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::FilterChanged("techno".to_string()));
    assert!(state.typing_field.is_some(), "the DJ types");

    let _ = update(&mut state, Message::SelectPanel(Panel::Library));

    assert!(
        state.typing_field.is_none(),
        "the panel that is changed gives the keyboard back"
    );

    play_deck_a(&mut state);

    assert!(
        state.dj.deck(DECK_A).playing,
        "the studio must answer again in the new panel"
    );
}

#[test]
fn the_mouse_gives_the_keyboard_back() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::FilterChanged("techno".to_string()));
    assert!(state.typing_field.is_some(), "the DJ types");

    let _ = update(&mut state, Message::MousePressed);

    assert!(
        state.typing_field.is_none(),
        "the mouse gives the keyboard back to the studio"
    );

    play_deck_a(&mut state);

    assert!(
        state.dj.deck(DECK_A).playing,
        "the studio must answer again after the mouse was used"
    );
}
