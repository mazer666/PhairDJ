// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the reference of the shortcuts and of the search in it.
//!
//! The search narrows the reference down, it does not care about the
//! case and the shortcuts of the studio wait while the search field has
//! the keyboard of the DJ.

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::Intent;

use super::super::keymap::Keymap;
use super::*;

/// The reference of the shortcuts, filtered by a search.
fn reference(state: &AppState, search: &str) -> Vec<crate::panels::shortcuts::Shortcut> {
    crate::panels::shortcuts::groups(
        state.keymap.core_map(),
        state.keymap.shipped_map(),
        search,
        ShortcutsFilter::All,
    )
    .iter()
    .flat_map(|group| group.shortcuts.iter().cloned())
    .collect()
}

#[test]
fn the_search_narrows_the_reference_down() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    let _ = update(
        &mut state,
        Message::ShortcutsSearchChanged("hot cue".to_string()),
    );

    assert_eq!(
        state.typing_field,
        Some(crate::app::TextField::ShortcutsSearch),
        "the keyboard belongs to the search field"
    );

    let lines = reference(&state, &state.shortcuts_search);

    assert!(!lines.is_empty(), "the search must find the hot cues");
    for line in &lines {
        assert!(
            line.label.to_lowercase().contains("hot cue"),
            "the line '{}' does not fit to the search",
            line.label
        );
    }
}

#[test]
fn the_search_ignores_the_case() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    let _ = update(
        &mut state,
        Message::ShortcutsSearchChanged("HOT CUE".to_string()),
    );
    let upper = reference(&state, &state.shortcuts_search);

    let _ = update(
        &mut state,
        Message::ShortcutsSearchChanged("hot cue".to_string()),
    );
    let lower = reference(&state, &state.shortcuts_search);

    assert_eq!(
        upper.len(),
        lower.len(),
        "the search must not care about the case"
    );
    assert!(!upper.is_empty(), "the search must find the hot cues");
}

#[test]
fn the_shortcuts_wait_while_the_search_field_has_the_keyboard() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    let _ = update(
        &mut state,
        Message::ShortcutsSearchChanged("deck".to_string()),
    );
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::Escape), Modifiers::default()),
    );

    assert!(
        !state.dj.mixer().panic_mute,
        "the panic mute must not fire while the DJ types in the search field"
    );

    // The search is cleared: the keyboard belongs to the DJ again.
    let _ = update(&mut state, Message::ClearShortcutsSearch);
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::Escape), Modifiers::default()),
    );

    assert!(
        state.dj.mixer().panic_mute,
        "the panic mute must fire again when the field is left"
    );
}

#[test]
fn the_map_of_the_window_is_the_live_map() {
    let directory = tempfile::tempdir().unwrap();
    let state = state_in(directory.path());

    let (map, warnings) = Keymap::load(None, Some(&user_keymap(&state)));
    assert!(warnings.is_empty(), "{warnings:?}");

    assert_eq!(
        map.core_map().bindings().len(),
        state.keymap.core_map().bindings().len(),
        "the map of the window and the map of the file must agree"
    );
}

#[test]
fn the_reference_opens_and_closes_again() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    shortcuts::open(&mut state);
    assert!(state.panel.is_shortcuts());

    shortcuts::toggle(&mut state);
    assert!(!state.panel.is_shortcuts());
}

#[test]
fn the_reference_names_the_action_of_a_key() {
    let directory = tempfile::tempdir().unwrap();
    let state = state_in(directory.path());

    let lines = reference(&state, "");

    assert!(!lines.is_empty(), "the reference must not be empty");
    assert!(
        lines.iter().any(|line| line.intent
            == Intent::TogglePlay {
                deck: phairdj_core::config::keymap::Deck::A
            }),
        "the play button of deck A must be named"
    );
}
