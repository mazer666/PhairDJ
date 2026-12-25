// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! panels/shortcuts_tests.rs — the tests of the reference of the
//! keyboard shortcuts.
//!
//! The reference is built from the live map of the window: the tests
//! prove that every binding of the map appears in the reference, that
//! no group of the reference is empty and that the shortcut opens and
//! closes the panel again.

use phairdj_core::config::keymap::Intent;

use crate::app::{bootstrap_with, update, AppState, BootstrapPaths, Message, Panel};
use crate::panels::shortcuts::{self, Category};

/// A state of the application with the shipped map.
fn state_with_shipped_map() -> AppState {
    let directory = tempfile::tempdir().expect("the temporary directory exists");

    bootstrap_with(&BootstrapPaths {
        settings_file: directory.path().join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.path().join("library.db"),
        cache_root: directory.path().join("cache"),
    })
}

#[test]
fn the_reference_shows_every_binding_of_the_map() {
    let state = state_with_shipped_map();
    let bindings = state.keymap.bindings();
    let groups = shortcuts::groups(bindings, "");

    let lines: Vec<&shortcuts::Shortcut> = groups
        .iter()
        .flat_map(|group| group.shortcuts.iter())
        .collect();

    assert_eq!(
        lines.len(),
        bindings.len(),
        "the reference must show every binding of the map"
    );

    for binding in bindings {
        let combo = shortcuts::key_combo(&binding.key);
        let label = shortcuts::action_label(&binding.intent);

        assert!(
            lines.iter().any(|line| line.keys == combo
                && line.label == label
                && line.intent_text == binding.intent.as_string()),
            "the binding '{}' ({combo}) must appear in the reference",
            binding.intent_text
        );
    }
}

#[test]
fn no_group_of_the_reference_is_empty() {
    let state = state_with_shipped_map();
    let groups = shortcuts::groups(state.keymap.bindings(), "");

    assert!(!groups.is_empty(), "the reference must not be empty");

    for group in &groups {
        assert!(
            !group.shortcuts.is_empty(),
            "the group '{}' must carry at least one line",
            group.title
        );
        assert!(!group.title.trim().is_empty(), "a group needs a title");
    }
}

#[test]
fn every_action_of_the_vocabulary_carries_a_name() {
    for intent in Intent::all() {
        let label = shortcuts::action_label(&intent);

        assert!(
            !label.trim().is_empty(),
            "the action '{}' has no name",
            intent.as_string()
        );
    }
}

#[test]
fn the_bindings_are_grouped_the_way_a_dj_works() {
    let state = state_with_shipped_map();
    let groups = shortcuts::groups(state.keymap.bindings(), "");

    let titles: Vec<&str> = groups.iter().map(|group| group.title).collect();
    assert_eq!(
        titles,
        vec![
            Category::DeckA.title(),
            Category::DeckB.title(),
            Category::Sampler.title(),
            Category::MixerAndView.title(),
        ],
        "the groups must stand in the order a DJ works in"
    );

    // The split cue belongs to the mixer and the view of the studio.
    let mixer = groups
        .iter()
        .find(|group| group.title == Category::MixerAndView.title())
        .expect("the group of the mixer and the view must be there");
    assert!(
        mixer
            .shortcuts
            .iter()
            .any(|line| line.label == "Toggle Split Cue" && line.keys == "Ctrl+Shift+M"),
        "the split cue must stand in the group of the mixer"
    );
}

#[test]
fn the_button_of_the_header_opens_and_closes_the_reference() {
    let mut state = state_with_shipped_map();

    assert_eq!(state.panel, Panel::Studio);

    let _ = update(&mut state, Message::ToggleShortcuts);
    assert_eq!(state.panel, Panel::Shortcuts);

    let _ = update(&mut state, Message::ToggleShortcuts);
    assert_eq!(state.panel, Panel::Studio);
}

#[test]
fn the_shortcut_opens_and_closes_the_reference() {
    let mut state = state_with_shipped_map();

    let _ = update(&mut state, Message::Hotkey(Intent::ToggleShortcutsHelp));
    assert_eq!(state.panel, Panel::Shortcuts);

    let _ = update(&mut state, Message::Hotkey(Intent::ToggleShortcutsHelp));
    assert_eq!(state.panel, Panel::Studio);
}

#[test]
fn the_reference_closes_back_to_the_panel_the_dj_came_from() {
    let mut state = state_with_shipped_map();

    let _ = update(&mut state, Message::SelectPanel(Panel::Library));

    let _ = update(&mut state, Message::ToggleShortcuts);
    assert_eq!(state.panel, Panel::Shortcuts);

    let _ = update(&mut state, Message::ToggleShortcuts);
    assert_eq!(
        state.panel,
        Panel::Library,
        "the reference must close back to the panel the DJ came from"
    );
}

#[test]
fn the_panel_of_the_reference_renders() {
    let state = state_with_shipped_map();

    // The panel builds without a window: a broken reference would
    // panic here instead of in the middle of a set.
    let _ = shortcuts::view(&state);
}
