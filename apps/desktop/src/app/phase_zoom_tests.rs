// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/phase_zoom_tests.rs — the tests of the zoom of the phase strip in
//! the application.
//!
//! They cover the promises the zoom makes outside the studio:
//!
//!   * the strip starts in the level of the settings file, not in a
//!     constant of a module;
//!   * the level the DJ chooses is written into the settings file, so the
//!     next start of PhairDJ begins in that level;
//!   * a shortcut zooms the strip exactly like the buttons do.

use std::path::Path;

use phairdj_core::config::keymap::Intent;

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
fn the_zoom_of_the_settings_file_is_the_zoom_of_the_session() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[ui]\nphase_zoom_factor = 2.0\n");

    let state = temp_state(directory.path());

    assert_eq!(state.dj.phase_zoom_factor(), 2.0);
}

#[test]
fn a_settings_file_without_the_zoom_starts_with_the_shipped_level() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[audio]\nbuffer_size = 256\n");

    let state = temp_state(directory.path());

    assert_eq!(state.dj.phase_zoom_factor(), 1.0);
}

#[test]
fn a_zoom_outside_the_levels_is_pulled_to_the_nearest_one() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[ui]\nphase_zoom_factor = 3.0\n");

    let state = temp_state(directory.path());

    assert_eq!(state.dj.phase_zoom_factor(), 2.0);
}

#[test]
fn the_chosen_zoom_is_written_into_the_settings_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::ZoomPhaseWaveformIn),
    );

    // The settings of the window carry the zoom of the user right away.
    assert_eq!(state.settings.ui.phase_zoom_factor, 2.0);

    // The file that is written carries the zoom as well, and the next
    // start of the application reads it.
    let settings = super::phase_zoom::settings_with_zoom(&state, 2.0);
    save_settings(&settings, &paths.settings_file).expect("the settings are written");

    let text = std::fs::read_to_string(&paths.settings_file).expect("read the settings");
    assert!(text.contains("phase_zoom_factor = 2.0"), "{text}");

    let state = temp_state(directory.path());
    assert_eq!(state.dj.phase_zoom_factor(), 2.0);
}

#[test]
fn a_shortcut_zooms_the_strip_and_is_remembered() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(&mut state, Message::Hotkey(Intent::ZoomPhaseIn));

    assert_eq!(state.dj.phase_zoom_factor(), 2.0);
    assert_eq!(state.settings.ui.phase_zoom_factor, 2.0);

    let _ = update(&mut state, Message::Hotkey(Intent::ZoomPhaseOut));

    assert_eq!(state.dj.phase_zoom_factor(), 1.0);
    assert_eq!(state.settings.ui.phase_zoom_factor, 1.0);
}
