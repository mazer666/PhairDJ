// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the controls of the mixer in the application.
//!
//! They cover the two promises the controls make outside the studio:
//!
//!   * the controls of the settings file are the controls the session
//!     starts with;
//!   * the controls the user chooses are written into the settings file,
//!     so the next start of PhairDJ begins with the mixer the DJ left.

use std::path::Path;

use phairdj_core::config::MixerSettings;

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
fn the_controls_of_the_settings_file_are_the_controls_of_the_session() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(
        directory.path(),
        "[mixer]\ncue_split_enabled = true\ncue_mix = 0.25\ncue_gain = 0.5\nmaster_gain = 0.8\n",
    );

    let state = temp_state(directory.path());
    let mixer = state.dj.mixer();

    assert!(mixer.cue_split_enabled);
    assert_eq!(mixer.cue_mix, 0.25);
    assert_eq!(mixer.cue_gain, 0.5);
    assert_eq!(mixer.master_gain, 0.8);
}

#[test]
fn a_settings_file_without_the_controls_starts_with_the_defaults() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[audio]\nbuffer_size = 256\n");

    let state = temp_state(directory.path());
    let mixer = state.dj.mixer();

    assert!(!mixer.cue_split_enabled);
    assert_eq!(mixer.cue_mix, 0.0);
    assert_eq!(mixer.cue_gain, 0.8);
    assert_eq!(mixer.master_gain, 1.0);
}

#[test]
fn the_chosen_controls_are_written_into_the_settings_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueMix(0.4)),
    );
    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueGain(0.6)),
    );
    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetMasterGain { value: 0.9 }),
    );
    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::ToggleCueSplit),
    );

    // The settings of the window carry the controls of the user right
    // away.
    assert_eq!(
        state.settings.mixer,
        MixerSettings {
            cue_split_enabled: true,
            cue_mix: 0.4,
            cue_gain: 0.6,
            master_gain: 0.9,
        }
    );

    // The file that is written carries the controls as well, and the
    // next start of the application reads them.
    let settings = super::mixer_session::settings_with_mixer(&state);
    save_settings(&settings, &paths.settings_file).expect("the settings are written");

    let text = std::fs::read_to_string(&paths.settings_file).expect("read the settings");
    assert!(text.contains("[mixer]"), "{text}");
    assert!(text.contains("cue_split_enabled = true"), "{text}");

    // The file is read back into the settings, so the values of the
    // mixer survive the way to the disk.
    let read_back = phairdj_core::config::Settings::load_with_user_file(None, &paths.settings_file)
        .expect("the settings are read");
    assert_eq!(
        read_back.mixer,
        MixerSettings {
            cue_split_enabled: true,
            cue_mix: 0.4,
            cue_gain: 0.6,
            master_gain: 0.9,
        }
    );

    let state = temp_state(directory.path());
    let mixer = state.dj.mixer();
    assert!(mixer.cue_split_enabled);
    assert_eq!(mixer.cue_mix, 0.4);
    assert_eq!(mixer.cue_gain, 0.6);
    assert_eq!(mixer.master_gain, 0.9);
}
