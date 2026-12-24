// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the choice of the output device.
//!
//! They cover the promise the settings panel makes: the device the user
//! chooses is written into the settings of the user and is used by the
//! engine at the next start of PhairDJ.
//!
//! The same promise holds for the headphone cue (AUDIO-009): the cue
//! device of the settings is read at the start and the choice of the
//! user is written into the settings file.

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

/// A state of a start-up in a temporary directory.
fn temp_state(directory: &Path) -> AppState {
    bootstrap_with(&temp_paths(directory))
}

#[test]
fn an_output_device_is_chosen_and_written_to_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::OutputDeviceSelected("Studio Monitor".to_string()),
    );

    assert_eq!(state.settings.audio.output_device, "Studio Monitor");

    save_settings(&state.settings, &paths.settings_file).expect("the settings are written");
    let text = std::fs::read_to_string(&paths.settings_file).unwrap();
    assert!(
        text.contains("output_device = \"Studio Monitor\""),
        "{text}"
    );
}

#[test]
fn the_device_of_the_system_is_chosen_with_the_empty_name() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    state.settings.audio.output_device = "Studio Monitor".to_string();

    let _ = update(&mut state, Message::OutputDeviceSelected(String::new()));

    assert_eq!(state.settings.audio.output_device, "");

    save_settings(&state.settings, &paths.settings_file).expect("the settings are written");
    let text = std::fs::read_to_string(&paths.settings_file).unwrap();
    assert!(text.contains("output_device = \"\""), "{text}");
}

#[test]
fn the_start_of_the_application_reads_the_output_device_of_the_settings() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(
        &paths.settings_file,
        "[audio]\noutput_device = \"Studio Monitor\"\n",
    )
    .unwrap();

    let state = bootstrap_with(&paths);

    // The device of the settings is not there on the machine of the
    // test, so the engine falls back to the device of the system and
    // says so; the application starts in any case.
    assert!(state
        .warnings
        .iter()
        .any(|warning| warning.contains("Studio Monitor")));
    assert_eq!(state.dj.output_device(), None);
}

#[test]
fn the_output_devices_of_the_system_are_read_at_the_start() {
    let directory = tempfile::tempdir().unwrap();
    let state = temp_state(directory.path());

    // The list comes from the audio backend; it is empty on a machine
    // without an audio device and never contains an empty name.
    assert!(state.output_devices.iter().all(|device| !device.is_empty()));
}

#[test]
fn the_output_devices_are_read_again_on_request() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = temp_state(directory.path());

    state.output_devices = vec!["A Device That Is Gone".to_string()];

    let _ = update(&mut state, Message::RefreshOutputDevices);

    assert!(!state
        .output_devices
        .contains(&"A Device That Is Gone".to_string()));
}

#[test]
fn a_cue_device_is_chosen_and_written_to_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::CueDeviceSelected("Studio Monitor".to_string()),
    );

    assert_eq!(state.settings.audio.cue_device, "Studio Monitor");

    save_settings(&state.settings, &paths.settings_file).expect("the settings are written");
    let text = std::fs::read_to_string(&paths.settings_file).unwrap();
    assert!(text.contains("cue_device = \"Studio Monitor\""), "{text}");
}

#[test]
fn the_main_output_is_chosen_as_the_cue_device_with_the_empty_name() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    state.settings.audio.cue_device = "Studio Monitor".to_string();

    let _ = update(&mut state, Message::CueDeviceSelected(String::new()));

    assert_eq!(state.settings.audio.cue_device, "");

    save_settings(&state.settings, &paths.settings_file).expect("the settings are written");
    let text = std::fs::read_to_string(&paths.settings_file).unwrap();
    assert!(text.contains("cue_device = \"\""), "{text}");
}

#[test]
fn the_start_of_the_application_reads_the_cue_device_of_the_settings() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(
        &paths.settings_file,
        "[audio]\ncue_device = \"Studio Monitor\"\n",
    )
    .unwrap();

    let state = bootstrap_with(&paths);

    // The cue device of the settings is not there on the machine of the
    // test, so the cue bus falls back to the main output and says so;
    // the application starts in any case.
    assert!(state
        .warnings
        .iter()
        .any(|warning| warning.contains("Studio Monitor")));
    assert_eq!(state.dj.active_cue_device(), None);
    assert!(!state.dj.has_cue_output());
}

#[test]
fn the_cue_device_of_the_settings_is_read_by_the_studio() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(
        &paths.settings_file,
        "[audio]\ncue_device = \"Studio Monitor\"\n",
    )
    .unwrap();

    let state = bootstrap_with(&paths);

    // The studio knows the device of the settings, even when the
    // device could not be opened.
    assert_eq!(state.dj.cue_device(), Some("Studio Monitor"));
}
