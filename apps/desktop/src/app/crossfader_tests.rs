// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the curve of the crossfader in the application (MIXER-003).
//!
//! They cover the two promises the curve makes outside the studio:
//!
//!   * the curve of the settings file is the curve the session starts
//!     with;
//!   * the curve the user chooses is written into the settings file, so
//!     the next start of PhairDJ mixes with the same curve.

use std::path::Path;

use phairdj_audio::CrossfaderCurve;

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
fn the_curve_of_the_settings_file_is_the_curve_of_the_session() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[audio]\ncrossfader_curve = \"linear\"\n");

    let state = temp_state(directory.path());

    assert_eq!(state.dj.crossfader_curve(), CrossfaderCurve::Linear);
}

#[test]
fn a_settings_file_without_the_curve_starts_with_the_constant_power_curve() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[audio]\nbuffer_size = 256\n");

    let state = temp_state(directory.path());

    assert_eq!(state.dj.crossfader_curve(), CrossfaderCurve::ConstantPower);
}

#[test]
fn the_chosen_curve_is_written_into_the_settings_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCrossfaderCurve(
            CrossfaderCurve::ScratchCut,
        )),
    );

    // The settings of the window carry the curve of the user right away.
    assert_eq!(
        state.settings.audio.crossfader_curve,
        phairdj_core::config::CrossfaderCurve::ScratchCut
    );

    // The file that is written carries the curve as well, and the next
    // start of the application reads it.
    let settings = super::crossfader::settings_with_curve(&state, CrossfaderCurve::ScratchCut);
    save_settings(&settings, &paths.settings_file).expect("the settings are written");

    let text = std::fs::read_to_string(&paths.settings_file).expect("read the settings");
    assert!(
        text.contains("crossfader_curve = \"scratch_cut\""),
        "{text}"
    );

    let state = temp_state(directory.path());
    assert_eq!(state.dj.crossfader_curve(), CrossfaderCurve::ScratchCut);
}
