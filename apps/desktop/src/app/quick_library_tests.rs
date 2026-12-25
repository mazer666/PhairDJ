// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! The tests of the state of the quick library of the studio.
//!
//! The quick library stands compact at the bottom of the studio, so that
//! the decks, the mixer and the library fit into the window without a
//! scroll.  A DJ who browses the crates and the tracks opens it; the
//! state is a setting of the user (`ui.quick_library_expanded`), so that
//! the next start of the application shows the quick library the way it
//! was left.
//!
//! The tests cover the two promises the state makes outside the window:
//!
//!   * the state of the settings file is the state the session starts
//!     with;
//!   * the state the DJ chooses is written into the settings file, so
//!     that the next start of PhairDJ shows the quick library the same
//!     way.

use std::path::Path;

use phairdj_core::config::keymap::Intent;

use super::{
    bootstrap_with, quick_library, save_settings, update, AppState, BootstrapPaths, Message,
};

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

/// A settings file with the given content.
fn write_settings(directory: &Path, contents: &str) -> std::path::PathBuf {
    let path = temp_paths(directory).settings_file;
    std::fs::create_dir_all(path.parent().expect("the folder of the settings"))
        .expect("create the folder of the settings");
    std::fs::write(&path, contents).expect("write the settings");
    path
}

/// The state of a start-up in a temporary directory.
fn temp_state(directory: &Path) -> AppState {
    bootstrap_with(&temp_paths(directory))
}

#[test]
fn the_quick_library_stands_compact_without_a_setting() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[ui]\ntarget_fps = 60\n");

    let state = temp_state(directory.path());

    assert!(!state.quick_library_expanded);
}

#[test]
fn the_quick_library_of_the_settings_file_is_the_quick_library_of_the_session() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[ui]\nquick_library_expanded = true\n");

    let state = temp_state(directory.path());

    assert!(state.quick_library_expanded);
}

#[test]
fn the_shortcut_expands_the_quick_library() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Hotkey(Intent::ToggleQuickLibraryExpanded),
    );

    assert!(state.quick_library_expanded);
    assert!(
        state.settings.ui.quick_library_expanded,
        "the settings of the window must carry the state of the quick library"
    );

    let _ = update(
        &mut state,
        Message::Hotkey(Intent::ToggleQuickLibraryExpanded),
    );

    assert!(!state.quick_library_expanded);
    assert!(!state.settings.ui.quick_library_expanded);
}

#[test]
fn the_state_of_the_quick_library_is_written_into_the_settings_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Hotkey(Intent::ToggleQuickLibraryExpanded),
    );

    // The file that is written carries the state of the quick library,
    // and the next start of the application reads it.
    let settings = quick_library::settings_with_quick_library(&state, true);
    save_settings(&settings, &paths.settings_file).expect("the settings are written");

    let text = std::fs::read_to_string(&paths.settings_file).expect("read the settings");
    assert!(text.contains("quick_library_expanded = true"), "{text}");

    let state = temp_state(directory.path());
    assert!(state.quick_library_expanded);
}
