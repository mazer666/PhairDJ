// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! app/settings_writer_tests.rs — the tests of the writer of the settings
//! file of the user.
//!
//! They cover the two promises the writer makes:
//!
//!   * **a change of the window is never lost.**  The snapshot carries
//!     every value of the live session, so the changes the DJ makes in
//!     a row survive together in the file of the user, and none of them
//!     overwrites another one.
//!   * **the writes keep their order.**  A write that a newer write has
//!     already replaced is dropped, so that the file of the user always
//!     carries the newest state of the window — even when two writes
//!     race with each other.

use std::path::Path;

use phairdj_core::config::{keymap::Intent, Settings};

use super::{bootstrap_with, settings_writer, update, AppState, BootstrapPaths, Message};
use crate::dj::DjMessage;
use crate::drawers::{DeckDrawer, StudioDrawer};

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

/// The state of a start-up in a temporary directory.
fn temp_state(directory: &Path) -> AppState {
    bootstrap_with(&temp_paths(directory))
}

/// The text of the settings file of the user.
fn written_settings(state: &AppState) -> String {
    std::fs::read_to_string(&state.settings_path).expect("read the settings")
}

#[test]
fn the_changes_of_the_window_survive_together_in_the_settings_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    // The DJ changes the window, one thing after the other, without
    // waiting for a write.
    let _ = update(
        &mut state,
        Message::Hotkey(Intent::ToggleQuickLibraryExpanded),
    );
    let _ = update(
        &mut state,
        Message::ToggleDeckDrawer {
            deck: 0,
            drawer: DeckDrawer::Cues,
        },
    );
    let _ = update(
        &mut state,
        Message::ToggleStudioDrawer(StudioDrawer::Sampler),
    );
    let _ = update(&mut state, Message::Dj(DjMessage::SetCueMix(0.4)));
    let _ = update(&mut state, Message::Dj(DjMessage::ToggleCueSplit));
    let _ = update(
        &mut state,
        Message::Dj(DjMessage::ToggleTimeDisplay { deck: 0 }),
    );

    // The write that waits is written now.
    assert!(
        settings_writer::flush(&state).expect("the settings are written"),
        "a change that waits for its write must be written"
    );

    // Every change of the DJ is in the file of the user: none of them
    // overwrote another one.
    let text = written_settings(&state);
    assert!(text.contains("quick_library_expanded = true"), "{text}");
    assert!(text.contains("deck_a_drawer = \"cues\""), "{text}");
    assert!(text.contains("studio_drawer = \"sampler\""), "{text}");
    assert!(text.contains("cue_mix = 0.4"), "{text}");
    assert!(text.contains("cue_split_enabled = true"), "{text}");
    assert!(text.contains("time_remaining_mode = false"), "{text}");

    // The next start of the application reads them all.
    let read_back = phairdj_core::config::Settings::load_with_user_file(None, &state.settings_path)
        .expect("the settings are read");
    assert!(read_back.ui.quick_library_expanded);
    assert_eq!(
        read_back.ui.deck_a_drawer,
        phairdj_core::config::DeckDrawerState::Cues
    );
    assert_eq!(
        read_back.ui.studio_drawer,
        phairdj_core::config::StudioDrawerState::Sampler
    );
    assert_eq!(read_back.mixer.cue_mix, 0.4);
    assert!(read_back.mixer.cue_split_enabled);
    assert!(!read_back.ui.time_remaining_mode);
}

#[test]
fn the_newest_write_wins_the_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    // The DJ expands the quick library.
    let _ = update(
        &mut state,
        Message::Hotkey(Intent::ToggleQuickLibraryExpanded),
    );
    let older = settings_writer::request_snapshot(&state);

    // The DJ compacts it again.
    let _ = update(
        &mut state,
        Message::Hotkey(Intent::ToggleQuickLibraryExpanded),
    );
    let newer = settings_writer::request_snapshot(&state);

    assert!(
        older.sequence() < newer.sequence(),
        "the newer write must carry the bigger number"
    );

    // The writes reach the file in the wrong order: the newest one
    // first, the older one after it.
    newer.write().expect("the newest write reaches the file");
    older.write().expect("the older write is dropped");

    // The file carries the newest state of the window: the older write
    // did not overwrite it.
    let text = written_settings(&state);
    assert!(text.contains("quick_library_expanded = false"), "{text}");
    assert_eq!(
        settings_writer::written_sequence(&state.settings_path),
        newer.sequence(),
        "the older write must not have reached the file"
    );
}

#[test]
fn the_writes_of_two_threads_do_not_mix() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::Hotkey(Intent::ToggleQuickLibraryExpanded),
    );
    let older = settings_writer::request_snapshot(&state);

    let _ = update(
        &mut state,
        Message::Hotkey(Intent::ToggleQuickLibraryExpanded),
    );
    let newer = settings_writer::request_snapshot(&state);

    // The two writes race with each other: the file is written by one
    // writer at a time, and the newest state wins.
    let first = std::thread::spawn(move || older.write());
    let second = std::thread::spawn(move || newer.write());

    first
        .join()
        .expect("the thread of the older write ends")
        .expect("the older write ends");
    second
        .join()
        .expect("the thread of the newer write ends")
        .expect("the newer write ends");

    // The file is a whole file, and it carries the newest state.
    let text = written_settings(&state);
    assert!(text.contains("quick_library_expanded = false"), "{text}");
    assert!(text.contains("[mixer]"), "{text}");

    let read_back = phairdj_core::config::Settings::load_with_user_file(None, &state.settings_path)
        .expect("the settings are read");
    assert!(!read_back.ui.quick_library_expanded);
}

#[test]
fn the_change_that_waits_is_written_at_the_end_of_the_session() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::ToggleDeckDrawer {
            deck: 0,
            drawer: DeckDrawer::Loops,
        },
    );

    // The write waits in the background: the file of the user is not
    // there yet.
    assert!(!state.settings_path.exists());

    // The application ends: the change of the DJ is written, so that
    // the next start shows the drawer the way the DJ left it.
    drop(state);

    let text = std::fs::read_to_string(temp_paths(directory.path()).settings_file)
        .expect("the settings are written");
    assert!(text.contains("deck_a_drawer = \"loops\""), "{text}");
}

#[cfg(unix)]
#[test]
fn the_file_of_the_user_stays_private() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::ToggleStudioDrawer(StudioDrawer::Macros),
    );
    settings_writer::flush(&state).expect("the settings are written");

    let mode = std::fs::metadata(&state.settings_path)
        .expect("the settings of the user")
        .permissions()
        .mode();

    assert_eq!(
        mode & 0o777,
        0o600,
        "the settings file of the user belongs to the user alone"
    );
}

// ---------------------------------------------------------------------------
// The answers of the writes
// ---------------------------------------------------------------------------

/// The answer of a write of the settings file of the user.
///
/// The answer carries the number of the write: the window uses it to
/// recognise an answer that arrives late (Wave 49).
fn saved(sequence: u64, settings: Settings) -> Message {
    Message::SettingsSaved(Ok(Box::new(super::SavedSettings::new(sequence, settings))))
}

/// The number of the times the audio streams were opened again.
fn reopenings(state: &AppState) -> usize {
    state
        .dj
        .dispatched()
        .iter()
        .filter(|command| matches!(command, crate::dj::EngineCommand::ReopenAudio { .. }))
        .count()
}

/// The settings of a stream that runs at another rate.
fn faster_settings(state: &AppState) -> Settings {
    let mut settings = state.settings.clone();
    settings.audio.sample_rate = 48_000;
    settings.audio.buffer_size = 256;
    settings
}

#[test]
fn the_newest_answer_of_a_write_opens_the_streams_again() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let changed = faster_settings(&state);

    // The write was asked for: the answer carries its number.
    let sequence =
        settings_writer::request(changed.clone(), state.settings_path.clone()).sequence();

    let _ = update(&mut state, saved(sequence, changed));

    // The answer of the newest write is applied: the streams run with
    // the new configuration.
    assert_eq!(state.settings.audio.sample_rate, 48_000);
    assert_eq!(state.dj.sample_rate(), 48_000);
    assert_eq!(state.dj.buffer_size(), 256);
    assert_eq!(state.latest_saved_sequence, sequence);
    assert_eq!(reopenings(&state), 1);
}

#[test]
fn a_late_answer_of_a_write_does_not_take_the_window_back() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    // The DJ asks for two writes: the older one and the newer one.
    let older = settings_writer::request_snapshot(&state);
    let newer = settings_writer::request_snapshot(&state);

    assert!(older.sequence() < newer.sequence());

    let changed = faster_settings(&state);

    // The answer of the newer write arrives first and is applied.
    let _ = update(&mut state, saved(newer.sequence(), changed.clone()));

    assert_eq!(state.settings.audio.sample_rate, 48_000);
    assert_eq!(state.dj.sample_rate(), 48_000);
    assert_eq!(reopenings(&state), 1);

    // The answer of the older write arrives late: it is dropped.
    let mut stale = state.settings.clone();
    stale.audio.sample_rate = 44_100;
    stale.audio.buffer_size = 128;

    let _ = update(&mut state, saved(older.sequence(), stale));

    // The window keeps the settings of the newer write ...
    assert_eq!(state.settings.audio.sample_rate, 48_000);
    assert_eq!(state.settings.audio.buffer_size, 256);
    // ... the studio keeps the new configuration ...
    assert_eq!(state.dj.sample_rate(), 48_000);
    assert_eq!(state.dj.buffer_size(), 256);
    // ... and the streams were not opened again.
    assert_eq!(reopenings(&state), 1);
    assert_eq!(state.latest_saved_sequence, newer.sequence());
}

#[test]
fn an_answer_that_is_older_than_the_one_the_window_holds_is_dropped() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    // One write was asked for: the writer knows the number one.
    let _ = settings_writer::request_snapshot(&state);

    // An answer that carries a bigger number is the newest one the
    // window has seen.
    let changed = faster_settings(&state);
    let _ = update(&mut state, saved(5, changed));

    assert_eq!(state.settings.audio.sample_rate, 48_000);
    assert_eq!(state.latest_saved_sequence, 5);

    // An answer that carries a number between the two is old: the
    // window keeps what it holds.
    let mut stale = state.settings.clone();
    stale.audio.sample_rate = 44_100;
    stale.audio.buffer_size = 128;

    let _ = update(&mut state, saved(3, stale));

    assert_eq!(state.settings.audio.sample_rate, 48_000);
    assert_eq!(state.dj.sample_rate(), 48_000);
    assert_eq!(reopenings(&state), 1);
    assert_eq!(state.latest_saved_sequence, 5);
}
