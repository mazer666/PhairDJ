// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the reference of the shortcuts and of the rebinding of a
//! key.
//!
//! The tests prove that the search narrows the reference down, that a
//! rebinding changes the map of the window at once, that it is written
//! into the file of the user and that the reset brings the shipped
//! bindings back.
//!
//! The tests are split into three files, so that every file stays short
//! enough to be read in one go:
//!
//!   * `shortcuts_tests/rebind.rs` — the rebinding of a key and the
//!     file of the user;
//!   * `shortcuts_tests/search.rs` — the reference of the shortcuts and
//!     the search in it;
//!   * `shortcuts_tests/revert.rs` — the revert of one action.

mod rebind;
mod revert;
mod search;

use std::path::Path;

use iced::keyboard::{Key, Modifiers};
use phairdj_core::config::keymap::Intent;

use super::keymap;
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

/// The modifiers of a key with the control key held down.
fn control() -> Modifiers {
    Modifiers::CTRL
}

/// Bind a key to an action of the window.
fn bind(state: &mut AppState, intent: Intent, key: Key, modifiers: Modifiers) {
    let _ = update(state, Message::ShortcutsRebindRequested(intent));
    let _ = update(state, Message::KeyPressed(key, modifiers));
}
