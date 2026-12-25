// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the reference of the shortcuts and of the rebinding of a
//! key.
//!
//! The tests prove that the search narrows the reference down, that a
//! rebinding changes the map of the window at once, that it is written
//! into the file of the user and that the reset brings the shipped
//! bindings back.

use std::path::Path;

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::Intent;

use super::keymap::{self, Keymap};
use super::*;
use crate::app::shortcuts;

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

/// A state of the application in a temporary directory.
fn state_in(directory: &Path) -> AppState {
    bootstrap_with(&temp_paths(directory))
}

/// The path of the key map of the user of a state.
fn user_keymap(state: &AppState) -> std::path::PathBuf {
    keymap::user_keymap_path(&state.settings_path)
}

#[test]
fn a_rebinding_changes_the_map_of_the_window_at_once() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    let _ = update(
        &mut state,
        Message::ShortcutsRebindRequested(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );
    assert!(
        state.shortcuts_rebind.is_some(),
        "the action must wait for a key"
    );

    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::F12), Modifiers::CTRL | Modifiers::ALT),
    );

    assert!(
        state.shortcuts_rebind.is_none(),
        "the action must not wait for a key any more"
    );
    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F12), Modifiers::CTRL | Modifiers::ALT),
        Some(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the new key must be in force at once"
    );
    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        None,
        "the old key must be free"
    );
}

#[test]
fn a_rebinding_is_written_into_the_file_of_the_user() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());
    let path = user_keymap(&state);

    let _ = update(
        &mut state,
        Message::ShortcutsRebindRequested(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::F12), Modifiers::CTRL | Modifiers::ALT),
    );

    assert!(path.exists(), "the key map of the user must be written");
    assert!(
        !path.with_extension("toml.tmp").exists(),
        "the temporary file must be gone"
    );

    let text = std::fs::read_to_string(&path).expect("the file must be readable");
    assert!(
        text.contains("deck.A.toggle_play"),
        "the file must hold the new binding: {text}"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mode = std::fs::metadata(&path)
            .expect("the file")
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            0o600,
            "the file must belong to the user alone"
        );
    }
}

#[test]
fn the_binding_of_the_user_is_in_force_at_the_next_start() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    let _ = update(
        &mut state,
        Message::ShortcutsRebindRequested(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::F12), Modifiers::CTRL | Modifiers::ALT),
    );

    // The next start reads the file of the user again.
    let next = state_in(directory.path());

    assert_eq!(
        next.keymap
            .resolve(Key::Named(Named::F12), Modifiers::CTRL | Modifiers::ALT),
        Some(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the binding of the user must survive the restart"
    );
    assert_eq!(
        next.keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        None,
        "the released key must stay free"
    );
}

#[test]
fn a_rebinding_resolves_the_conflict_of_the_key() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    // F5 is the jump to the cue point of deck A.
    let _ = update(
        &mut state,
        Message::ShortcutsRebindRequested(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::F5), Modifiers::default()),
    );
    let _ = update(&mut state, Message::ShortcutsConflictTake);

    let jump = state
        .keymap
        .core_map()
        .bindings()
        .iter()
        .find(|binding| {
            binding.intent
                == Intent::JumpToCue {
                    deck: phairdj_core::config::keymap::Deck::A,
                }
        })
        .map(|binding| binding.key.key.clone());

    assert!(
        jump.is_none(),
        "the action that held the key must not fire on it any more"
    );
}

#[test]
fn the_escape_key_cancels_the_rebinding() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());
    let before = state.keymap.core_map().bindings().len();

    let _ = update(
        &mut state,
        Message::ShortcutsRebindRequested(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::Escape), Modifiers::default()),
    );

    assert!(
        state.shortcuts_rebind.is_none(),
        "the rebinding must be cancelled"
    );
    assert_eq!(
        state.keymap.core_map().bindings().len(),
        before,
        "the map must not have changed"
    );
    assert!(
        !user_keymap(&state).exists(),
        "no file must be written for a cancelled rebinding"
    );
}

#[test]
fn a_key_that_carries_text_without_a_modifier_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());
    let before = state.keymap.core_map().bindings().len();

    let _ = update(
        &mut state,
        Message::ShortcutsRebindRequested(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Character("a".into()), Modifiers::default()),
    );

    assert!(
        state.shortcuts_rebind.is_some(),
        "the action must wait for another key"
    );
    assert_eq!(
        state.keymap.core_map().bindings().len(),
        before,
        "the map must not have changed"
    );
    assert!(
        state.shortcuts_notice.is_some(),
        "the DJ must learn why the key was refused"
    );
}

#[test]
fn the_reset_brings_the_shipped_bindings_back() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    let _ = update(
        &mut state,
        Message::ShortcutsRebindRequested(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::F5), Modifiers::default()),
    );

    let _ = update(&mut state, Message::ResetShortcuts);

    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the shipped binding must be in force again"
    );
    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F5), Modifiers::default()),
        Some(Intent::JumpToCue {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the shipped binding of the key must be in force again"
    );

    // The file of the user holds no change any more.
    let next = state_in(directory.path());
    assert_eq!(
        next.keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the reset must survive the restart"
    );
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

    let groups = crate::panels::shortcuts::groups(
        state.keymap.core_map(),
        state.keymap.shipped_map(),
        &state.shortcuts_search,
        ShortcutsFilter::All,
    );
    let lines: Vec<&crate::panels::shortcuts::Shortcut> = groups
        .iter()
        .flat_map(|group| group.shortcuts.iter())
        .collect();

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
    let upper = crate::panels::shortcuts::groups(
        state.keymap.core_map(),
        state.keymap.shipped_map(),
        &state.shortcuts_search,
        ShortcutsFilter::All,
    );

    let _ = update(
        &mut state,
        Message::ShortcutsSearchChanged("hot cue".to_string()),
    );
    let lower = crate::panels::shortcuts::groups(
        state.keymap.core_map(),
        state.keymap.shipped_map(),
        &state.shortcuts_search,
        ShortcutsFilter::All,
    );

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

// ---------------------------------------------------------------------------
// The revert of one action
// ---------------------------------------------------------------------------

/// The modifiers of a key with the control key held down.
fn control() -> Modifiers {
    Modifiers::CTRL
}

/// Bind a key to an action of the window.
fn bind(state: &mut AppState, intent: Intent, key: Key, modifiers: Modifiers) {
    let _ = update(state, Message::ShortcutsRebindRequested(intent));
    let _ = update(state, Message::KeyPressed(key, modifiers));
}

#[test]
fn the_revert_brings_the_shipped_binding_of_one_action_back() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    // Two actions of the user: the play button and the jump to the cue
    // point of deck A.
    bind(
        &mut state,
        Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        },
        Key::Character("z".into()),
        control(),
    );
    bind(
        &mut state,
        Intent::JumpToCue {
            deck: phairdj_core::config::keymap::Deck::A,
        },
        Key::Character("y".into()),
        control(),
    );

    // Only the play button goes back to the shipped binding.
    let _ = update(
        &mut state,
        Message::RevertShortcut(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );

    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the reverted action must carry the shipped key again"
    );
    assert_eq!(
        state.keymap.resolve(Key::Character("y".into()), control()),
        Some(Intent::JumpToCue {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the other change of the user must stay in place"
    );
    assert_eq!(
        state.keymap.resolve(Key::Character("z".into()), control()),
        None,
        "the key of the reverted action must be free"
    );
}

#[test]
fn the_revert_is_written_into_the_file_of_the_user() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());
    let path = user_keymap(&state);

    bind(
        &mut state,
        Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        },
        Key::Character("z".into()),
        control(),
    );
    bind(
        &mut state,
        Intent::JumpToCue {
            deck: phairdj_core::config::keymap::Deck::A,
        },
        Key::Character("y".into()),
        control(),
    );

    let _ = update(
        &mut state,
        Message::RevertShortcut(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );

    assert!(path.exists(), "the key map of the user must be written");
    assert!(
        !path.with_extension("toml.tmp").exists(),
        "the temporary file must be gone"
    );

    let text = std::fs::read_to_string(&path).expect("the file must be readable");
    assert!(
        text.contains("deck.A.jump_to_cue"),
        "the file must hold the change that stays: {text}"
    );
    assert!(
        !text.contains("deck.A.toggle_play"),
        "the file must not hold the reverted change: {text}"
    );

    // The next start reads the file of the user again.
    let next = state_in(directory.path());
    assert_eq!(
        next.keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the shipped binding must be in force again"
    );
    assert_eq!(
        next.keymap.resolve(Key::Character("y".into()), control()),
        Some(Intent::JumpToCue {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the other change must survive the restart"
    );
}

#[test]
fn the_revert_takes_the_shipped_key_back_from_the_action_that_held_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    // The jump to the cue point of deck A takes the key of the play
    // button of deck A: the play button has no key any more.
    bind(
        &mut state,
        Intent::JumpToCue {
            deck: phairdj_core::config::keymap::Deck::A,
        },
        Key::Named(Named::F1),
        Modifiers::default(),
    );
    let _ = update(&mut state, Message::ShortcutsConflictTake);

    let _ = update(
        &mut state,
        Message::RevertShortcut(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A,
        }),
    );

    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(Intent::TogglePlay {
            deck: phairdj_core::config::keymap::Deck::A
        }),
        "the shipped key must belong to the reverted action again"
    );
    assert_eq!(
        state.keymap.resolve(Key::Character("y".into()), control()),
        None,
        "the action that held the key must have no key any more"
    );
    assert!(
        state
            .shortcuts_notice
            .as_deref()
            .unwrap_or_default()
            .contains("deck.A.jump_to_cue"),
        "the DJ must learn that the other action lost its key: {:?}",
        state.shortcuts_notice
    );
}
