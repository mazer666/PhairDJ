// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the shortcuts of the studio.
//!
//! They live in their own file so that the module of the application
//! stays readable; the shortcuts are a mapping of keys to messages of
//! the studio, and the mapping is proven here.

use std::path::Path;

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::Intent;

use super::*;
use crate::dj::DjMessage;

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

    assert!(
        state.shortcuts_search_focused,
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
