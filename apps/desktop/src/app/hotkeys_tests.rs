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

use super::hotkeys::hotkey_from_key;
use super::keymap::Keymap;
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

#[test]
fn the_tab_key_moves_the_focus_to_the_other_deck() {
    crate::app::keymap::install(Keymap::load(None, None).0);

    let message =
        hotkey_from_key(Key::Named(Named::Tab), Modifiers::default()).expect("Tab is a shortcut");

    assert!(matches!(
        message,
        Message::Hotkey(Intent::ToggleFocusedDeck)
    ));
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
    crate::app::keymap::install(Keymap::load(None, None).0);

    assert!(
        hotkey_from_key(Key::Character("q".into()), Modifiers::default()).is_none(),
        "a character key must not trigger an action of the studio"
    );
}

#[test]
fn the_escape_key_releases_the_panic_mute() {
    crate::app::keymap::install(Keymap::load(None, None).0);

    let message = hotkey_from_key(Key::Named(Named::Escape), Modifiers::default())
        .expect("Escape is a shortcut");

    assert!(matches!(message, Message::Hotkey(Intent::TogglePanicMute)));
    assert!(matches!(
        crate::app::keymap::intent_message(Intent::TogglePanicMute),
        Some(DjMessage::TogglePanicMute)
    ));
}
