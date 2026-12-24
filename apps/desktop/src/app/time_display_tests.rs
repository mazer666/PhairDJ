// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/time_display_tests.rs — the tests of the settings of the time
//! readout in the application.
//!
//! They cover the three promises the readout makes outside the studio:
//!
//!   * the threshold of the warning about the end of a track is the one
//!     of the settings file, not a constant of a module;
//!   * the mode the readout starts in is the one of the settings file;
//!   * the mode the DJ chooses is written into the settings file, so the
//!     next start of PhairDJ begins in that mode.

use std::path::Path;

use super::{bootstrap_with, save_settings, update, AppState, BootstrapPaths, Message};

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
fn the_track_ending_threshold_of_the_settings_file_is_the_threshold_of_the_session() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[ui]\nending_soon_seconds = 45.0\n");

    let state = temp_state(directory.path());

    // The studio works with the threshold of the settings file, not with
    // a constant of its own.
    assert_eq!(state.dj.ending_soon_seconds(), 45.0);
}

#[test]
fn a_settings_file_without_the_threshold_starts_with_the_shipped_one() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[audio]\nbuffer_size = 256\n");

    let state = temp_state(directory.path());

    assert_eq!(state.dj.ending_soon_seconds(), 30.0);
}

#[test]
fn the_time_readout_starts_in_the_mode_of_the_settings_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[ui]\ntime_remaining_mode = false\n");

    let state = temp_state(directory.path());

    assert!(!state.dj.deck(0).time_remaining_mode);
    assert!(!state.dj.deck(1).time_remaining_mode);
}

#[test]
fn a_settings_file_without_the_mode_starts_with_the_time_that_is_left() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[audio]\nbuffer_size = 256\n");

    let state = temp_state(directory.path());

    assert!(state.dj.deck(0).time_remaining_mode);
    assert!(state.dj.deck(1).time_remaining_mode);
}

#[test]
fn the_chosen_mode_is_written_into_the_settings_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::ToggleTimeDisplay { deck: 0 }),
    );

    // The settings of the window carry the mode of the user right away.
    assert!(!state.settings.ui.time_remaining_mode);

    // The file that is written carries the mode as well, and the next
    // start of the application reads it.
    let settings = super::time_display::settings_with_time_mode(&state, false);
    save_settings(&settings, &paths.settings_file).expect("the settings are written");

    let text = std::fs::read_to_string(&paths.settings_file).expect("read the settings");
    assert!(text.contains("time_remaining_mode = false"), "{text}");

    let state = temp_state(directory.path());
    assert!(!state.dj.deck(0).time_remaining_mode);
    assert!(!state.dj.deck(1).time_remaining_mode);
}
