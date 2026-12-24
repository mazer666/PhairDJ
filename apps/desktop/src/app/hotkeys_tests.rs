// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! app/hotkeys_tests.rs — the tests of the shortcuts of the studio.
//!
//! They live in their own file so that the module of the application
//! stays readable; the shortcuts are a mapping of keys to messages of
//! the studio, and the mapping is proven here.

use std::path::Path;

use super::hotkeys::{hotkey_for, hotkey_message, Hotkey};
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
    use iced::keyboard::key::Named;
    use iced::keyboard::Key;

    assert_eq!(
        hotkey_for(Key::Named(Named::Tab)),
        Some(Hotkey::ToggleFocusedDeck)
    );
    assert!(matches!(
        hotkey_message(Hotkey::ToggleFocusedDeck),
        DjMessage::ToggleFocusedDeck
    ));
}

#[test]
fn the_tab_key_moves_the_focus_of_the_studio() {
    use iced::keyboard::key::Named;
    use iced::keyboard::Key;

    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    assert_eq!(state.dj.focused_deck(), 0, "the focus starts on deck A");

    let _ = update(
        &mut state,
        Message::Hotkey(hotkey_for(Key::Named(Named::Tab)).expect("Tab is a shortcut")),
    );

    assert_eq!(state.dj.focused_deck(), 1, "the focus moved to deck B");
}
