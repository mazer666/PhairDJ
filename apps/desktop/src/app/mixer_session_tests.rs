// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the controls of the mixer in the application.
//!
//! They cover the three promises the controls make outside the studio:
//!
//!   * the controls of the settings file are the controls the session
//!     starts with;
//!   * the controls the user chooses are written into the settings file,
//!     so the next start of PhairDJ begins with the mixer the DJ left;
//!   * a fader that moves waits before the file of the user is written,
//!     while a switch that is thrown is written right away.

use std::path::Path;
use std::time::{Duration, Instant};

use phairdj_core::config::MixerSettings;

use super::{
    bootstrap_with, mixer_session, save_settings, update, AppState, BootstrapPaths, Message,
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
            save_debounce_ms: 500,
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
            save_debounce_ms: 500,
        }
    );

    let state = temp_state(directory.path());
    let mixer = state.dj.mixer();
    assert!(mixer.cue_split_enabled);
    assert_eq!(mixer.cue_mix, 0.4);
    assert_eq!(mixer.cue_gain, 0.6);
    assert_eq!(mixer.master_gain, 0.9);
}

// ---------------------------------------------------------------------------
// The end of the session
// ---------------------------------------------------------------------------

#[test]
fn the_fader_that_waits_is_written_when_the_application_ends() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueMix(0.42)),
    );

    // The fader waits for its window: the file of the user is untouched.
    assert_eq!(state.mixer_session_writes, 0);
    assert!(state.mixer_session_dirty_at.is_some());
    assert!(!paths.settings_file.exists());

    // The application ends inside the window of the studio.  The wait is
    // over: the file of the user is written before the process goes away.
    drop(state);

    let text = std::fs::read_to_string(&paths.settings_file).expect("the settings are written");
    assert!(text.contains("[mixer]"), "{text}");
    assert!(text.contains("cue_mix = 0.42"), "{text}");
}

#[test]
fn the_session_that_waits_for_nothing_writes_nothing_at_its_end() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let paths = temp_paths(directory.path());
    let contents = "[audio]\nbuffer_size = 256\n";
    std::fs::create_dir_all(
        paths
            .settings_file
            .parent()
            .expect("the folder of the settings"),
    )
    .expect("create the folder of the settings");
    std::fs::write(&paths.settings_file, contents).expect("write the settings");

    let state = temp_state(directory.path());
    assert!(state.mixer_session_dirty_at.is_none());

    // The application ends with a mixer that waits for nothing: the file
    // of the user stays as it is.
    drop(state);

    let text = std::fs::read_to_string(&paths.settings_file).expect("the settings are still there");
    assert_eq!(text, contents);
}

#[test]
fn the_flush_of_the_session_writes_the_file_once_and_ends_the_wait() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueGain(0.35)),
    );

    assert!(mixer_session::flush_if_dirty(&mut state));
    assert_eq!(state.mixer_session_writes, 1);
    assert!(state.mixer_session_dirty_at.is_none());

    // The file of the user is current: a second flush writes nothing.
    assert!(!mixer_session::flush_if_dirty(&mut state));
    assert_eq!(state.mixer_session_writes, 1);
}

// ---------------------------------------------------------------------------
// The wait of the faders
// ---------------------------------------------------------------------------

/// The moment the last change of a fader happened.
fn rested_at(state: &AppState) -> Instant {
    state
        .mixer_session_dirty_at
        .expect("the fader waits to be written")
}

#[test]
fn the_steps_of_a_fader_are_written_once_after_the_window() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    for value in [0.1, 0.2, 0.3, 0.4, 0.5] {
        let _ = update(
            &mut state,
            Message::Dj(crate::dj::DjMessage::SetCueMix(value)),
        );
    }

    // The panel shows the fader that is active, but the file of the user
    // is untouched: the fader has not rested yet.
    assert_eq!(state.settings.mixer.cue_mix, 0.5);
    assert_eq!(state.mixer_session_writes, 0);

    // The wait of the faders is the one of the settings of the user.
    let wait = Duration::from_millis(u64::from(state.settings.mixer.save_debounce_ms()));

    // A tick before the window has passed writes nothing.
    let rested = rested_at(&state);
    assert!(
        mixer_session::flush_due(&mut state, rested + wait / 2).is_none(),
        "the window of the studio has not passed yet"
    );
    assert_eq!(state.mixer_session_writes, 0);
    assert!(state.mixer_session_dirty_at.is_some());

    // A tick after the window writes the file of the user once — the
    // whole burst of the fader becomes a single write.
    assert!(
        mixer_session::flush_due(&mut state, rested + wait).is_some(),
        "the fader rested, so the file of the user is written"
    );
    assert_eq!(state.mixer_session_writes, 1);
    assert!(state.mixer_session_dirty_at.is_none());

    // The next tick writes nothing: the file of the user is current.
    assert!(
        mixer_session::flush_due(&mut state, rested + wait + Duration::from_millis(100)).is_none(),
        "there is nothing left to write"
    );
    assert_eq!(state.mixer_session_writes, 1);
}

#[test]
fn the_wait_of_the_faders_is_the_one_of_the_settings_of_the_user() {
    // The wait is a setting of the user: a DJ who works on a slow
    // machine gives the file of the user more room.
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[mixer]\nsave_debounce_ms = 2000\n");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueMix(0.4)),
    );

    let rested = rested_at(&state);
    assert!(
        mixer_session::flush_due(&mut state, rested + Duration::from_millis(1000)).is_none(),
        "the wait of the user has not passed yet"
    );
    assert!(
        mixer_session::flush_due(&mut state, rested + Duration::from_millis(2000)).is_some(),
        "the wait of the user has passed, so the file of the user is written"
    );
    assert_eq!(state.mixer_session_writes, 1);
}

#[test]
fn the_wait_of_the_faders_survives_the_write_of_the_controls() {
    // The wait of the faders is not a control of the mixer: the write
    // of the controls must not carry a wait the user did not choose.
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[mixer]\nsave_debounce_ms = 1500\n");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueMix(0.4)),
    );
    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::ToggleCueSplit),
    );

    assert_eq!(state.settings.mixer.save_debounce_ms, 1500);

    let written = std::fs::read_to_string(state.settings_path.clone())
        .expect("the settings of the user are written");
    assert!(written.contains("save_debounce_ms = 1500"), "{written}");
}

#[test]
fn the_tick_of_the_studio_writes_the_fader_that_waited() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueMix(0.4)),
    );
    assert_eq!(state.mixer_session_writes, 0);

    // The fader rested for a moment.
    state.mixer_session_dirty_at = Some(Instant::now() - Duration::from_millis(600));

    let _ = update(&mut state, Message::Dj(crate::dj::DjMessage::Tick));

    assert_eq!(state.mixer_session_writes, 1);
    assert!(state.mixer_session_dirty_at.is_none());
}

#[test]
fn the_switch_of_the_split_cue_is_written_right_away() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::ToggleCueSplit),
    );

    assert!(state.settings.mixer.cue_split_enabled);
    assert_eq!(state.mixer_session_writes, 1);
    assert!(state.mixer_session_dirty_at.is_none());
}

#[test]
fn the_switch_of_the_split_cue_writes_the_fader_that_waits() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueMix(0.4)),
    );
    assert_eq!(state.mixer_session_writes, 0);

    // The switch writes the file of the user, and the write carries the
    // fader that waited: the wait is over.
    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::ToggleCueSplit),
    );

    assert_eq!(state.mixer_session_writes, 1);
    assert!(state.mixer_session_dirty_at.is_none());
    assert_eq!(state.settings.mixer.cue_mix, 0.4);
    assert!(state.settings.mixer.cue_split_enabled);
}

#[test]
fn the_window_that_closes_writes_the_fader_that_waits() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    // A fader that moved waits for the window of the studio: the file of
    // the user is not written yet.
    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetCueGain(0.35)),
    );

    assert!(state.mixer_session_dirty_at.is_some());
    assert_eq!(state.mixer_session_writes, 0);

    // The window is closed: the fader is written right away.
    let _ = update(&mut state, Message::WindowClosed);

    assert!(state.mixer_session_dirty_at.is_none());
    assert_eq!(state.mixer_session_writes, 1);

    let written = std::fs::read_to_string(state.settings_path.clone())
        .expect("the settings of the user are written");
    assert!(written.contains("cue_gain = 0.35"), "{written}");
}
