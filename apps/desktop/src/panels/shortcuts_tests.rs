// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! panels/shortcuts_tests.rs — the tests of the reference of the
//! keyboard shortcuts.
//!
//! The reference is built from the vocabulary of the map and from the
//! live map of the window: the tests prove that every action of the
//! vocabulary appears in the reference, also the action that has no
//! key, that a line that differs from the shipped map carries the badge
//! **CUSTOM**, that no group of the reference is empty and that the
//! shortcut opens and closes the panel again.

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::{Deck, Intent};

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

/// The lines of the reference of a state.
fn lines_of(state: &AppState) -> Vec<shortcuts::Shortcut> {
    shortcuts::groups(state.keymap.core_map(), state.keymap.shipped_map(), "")
        .into_iter()
        .flat_map(|group| group.shortcuts)
        .collect()
}

/// The line of an action in the reference of a state.
fn line_of(state: &AppState, intent: Intent) -> shortcuts::Shortcut {
    lines_of(state)
        .into_iter()
        .find(|line| line.intent == intent)
        .unwrap_or_else(|| {
            panic!(
                "the action '{}' must stand in the reference",
                intent.as_string()
            )
        })
}

/// Bind a key to an action of the window.
///
/// The binding is the way the DJ changes the map: the action waits for
/// the key and the key becomes its binding.
fn bind(state: &mut AppState, intent: Intent, key: Key, modifiers: Modifiers) {
    let _ = update(state, Message::ShortcutsRebindRequested(intent));
    let _ = update(state, Message::KeyPressed(key, modifiers));
}

#[test]
fn the_reference_shows_every_action_of_the_vocabulary() {
    let state = state_with_shipped_map();
    let lines = lines_of(&state);

    for intent in Intent::all() {
        assert!(
            lines.iter().any(|line| line.intent == intent),
            "the action '{}' must appear in the reference",
            intent.as_string()
        );
    }
}

#[test]
fn an_action_that_lost_its_key_stays_in_the_reference() {
    let mut state = state_with_shipped_map();

    // The jump to the cue point of deck A takes the key of the play
    // button of deck A; the play button has no key any more.
    bind(
        &mut state,
        Intent::JumpToCue { deck: Deck::A },
        Key::Named(Named::F1),
        Modifiers::default(),
    );

    let line = line_of(&state, Intent::TogglePlay { deck: Deck::A });

    assert!(!line.bound, "the action must have no key");
    assert_eq!(
        line.key_badge(),
        "UNBOUND",
        "the line must say that the action has no key"
    );
    assert!(
        line.custom_badge().is_some(),
        "the line must carry the badge of the change"
    );
}

#[test]
fn the_badge_of_the_change_marks_exactly_the_changed_line() {
    let mut state = state_with_shipped_map();

    // Nothing is changed yet: no line carries the badge.
    for line in lines_of(&state) {
        assert!(
            line.custom_badge().is_none(),
            "the line '{}' must not carry the badge of the change",
            line.label
        );
    }

    bind(
        &mut state,
        Intent::TogglePlay { deck: Deck::A },
        Key::Character("z".into()),
        Modifiers::CTRL,
    );

    let changed = lines_of(&state)
        .into_iter()
        .filter(|line| line.custom_badge().is_some())
        .collect::<Vec<_>>();

    assert_eq!(
        changed.len(),
        1,
        "exactly one line must carry the badge of the change"
    );
    assert_eq!(
        changed[0].intent,
        Intent::TogglePlay { deck: Deck::A },
        "the changed line must be the line of the rebound action"
    );
}

#[test]
fn the_search_finds_the_actions_without_a_key() {
    let mut state = state_with_shipped_map();

    bind(
        &mut state,
        Intent::JumpToCue { deck: Deck::A },
        Key::Named(Named::F1),
        Modifiers::default(),
    );

    let groups = shortcuts::groups(
        state.keymap.core_map(),
        state.keymap.shipped_map(),
        "unbound",
    );
    let lines: Vec<&shortcuts::Shortcut> = groups
        .iter()
        .flat_map(|group| group.shortcuts.iter())
        .collect();

    assert!(
        !lines.is_empty(),
        "the search must find the unbound actions"
    );
    for line in &lines {
        assert!(
            !line.bound,
            "the line '{}' must be an action without a key",
            line.label
        );
    }
}

#[test]
fn no_group_of_the_reference_is_empty() {
    let state = state_with_shipped_map();
    let groups = shortcuts::groups(state.keymap.core_map(), state.keymap.shipped_map(), "");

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
    let groups = shortcuts::groups(state.keymap.core_map(), state.keymap.shipped_map(), "");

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
