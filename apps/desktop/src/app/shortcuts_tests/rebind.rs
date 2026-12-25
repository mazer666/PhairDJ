// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the rebinding of a key.
//!
//! A rebinding changes the map of the window at once, it is written into
//! the file of the user and it survives the next start.  A key that
//! carries text without a modifier is refused, and the reset brings the
//! shipped bindings back.

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::Intent;

use super::*;

/// The action of the play button of deck A.
fn toggle_play() -> Intent {
    Intent::TogglePlay {
        deck: phairdj_core::config::keymap::Deck::A,
    }
}

#[test]
fn a_rebinding_changes_the_map_of_the_window_at_once() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    let _ = update(&mut state, Message::ShortcutsRebindRequested(toggle_play()));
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
        Some(toggle_play()),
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

    let _ = update(&mut state, Message::ShortcutsRebindRequested(toggle_play()));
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

    let _ = update(&mut state, Message::ShortcutsRebindRequested(toggle_play()));
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::F12), Modifiers::CTRL | Modifiers::ALT),
    );

    // The next start reads the file of the user again.
    let next = state_in(directory.path());

    assert_eq!(
        next.keymap
            .resolve(Key::Named(Named::F12), Modifiers::CTRL | Modifiers::ALT),
        Some(toggle_play()),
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
    let _ = update(&mut state, Message::ShortcutsRebindRequested(toggle_play()));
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

    let _ = update(&mut state, Message::ShortcutsRebindRequested(toggle_play()));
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

    let _ = update(&mut state, Message::ShortcutsRebindRequested(toggle_play()));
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

    let _ = update(&mut state, Message::ShortcutsRebindRequested(toggle_play()));
    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::F5), Modifiers::default()),
    );

    let _ = update(&mut state, Message::ResetShortcuts);

    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(toggle_play()),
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
        Some(toggle_play()),
        "the reset must survive the restart"
    );
}
