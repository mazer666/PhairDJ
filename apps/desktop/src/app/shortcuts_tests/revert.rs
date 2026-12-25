// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the revert of one action.
//!
//! The revert brings the shipped binding of one action back, it is
//! written into the file of the user and it takes the shipped key back
//! from the action that held it.

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::Intent;

use super::*;

/// The action of the play button of deck A.
fn toggle_play() -> Intent {
    Intent::TogglePlay {
        deck: phairdj_core::config::keymap::Deck::A,
    }
}

/// The action of the jump to the cue point of deck A.
fn jump_to_cue() -> Intent {
    Intent::JumpToCue {
        deck: phairdj_core::config::keymap::Deck::A,
    }
}

#[test]
fn the_revert_brings_the_shipped_binding_of_one_action_back() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = state_in(directory.path());

    // Two actions of the user: the play button and the jump to the cue
    // point of deck A.
    bind(
        &mut state,
        toggle_play(),
        Key::Character("z".into()),
        control(),
    );
    bind(
        &mut state,
        jump_to_cue(),
        Key::Character("y".into()),
        control(),
    );

    // Only the play button goes back to the shipped binding.
    let _ = update(&mut state, Message::RevertShortcut(toggle_play()));

    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(toggle_play()),
        "the reverted action must carry the shipped key again"
    );
    assert_eq!(
        state.keymap.resolve(Key::Character("y".into()), control()),
        Some(jump_to_cue()),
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
        toggle_play(),
        Key::Character("z".into()),
        control(),
    );
    bind(
        &mut state,
        jump_to_cue(),
        Key::Character("y".into()),
        control(),
    );

    let _ = update(&mut state, Message::RevertShortcut(toggle_play()));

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
        Some(toggle_play()),
        "the shipped binding must be in force again"
    );
    assert_eq!(
        next.keymap.resolve(Key::Character("y".into()), control()),
        Some(jump_to_cue()),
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
        jump_to_cue(),
        Key::Named(Named::F1),
        Modifiers::default(),
    );
    let _ = update(&mut state, Message::ShortcutsConflictTake);

    let _ = update(&mut state, Message::RevertShortcut(toggle_play()));

    assert_eq!(
        state
            .keymap
            .resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(toggle_play()),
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
