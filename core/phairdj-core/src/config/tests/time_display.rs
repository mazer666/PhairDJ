// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/tests/time_display.rs — the tests of the settings of the time
//! readout of a deck.
//!
//! Two settings belong to the readout of a deck: the threshold of the
//! warning about the end of a track and the mode the readout starts in.
//! The tests cover the default of the shipped file, the range the loader
//! accepts, the range the studio uses afterwards and the backward
//! compatibility with the settings files of the older builds.

use super::*;

// ---------------------------------------------------------------------------
// The threshold of the warning about the end of a track
// ---------------------------------------------------------------------------

#[test]
fn the_track_ending_threshold_is_thirty_seconds_by_default() {
    let settings = Settings::default();

    assert_eq!(settings.ui.ending_soon_seconds, 30.0);
    assert_eq!(settings.ui.ending_soon_seconds(), 30.0);
}

#[test]
fn the_shipped_defaults_ship_the_track_ending_threshold() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert_eq!(settings.ui.ending_soon_seconds(), 30.0);
}

#[test]
fn a_user_file_can_change_the_track_ending_threshold() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nending_soon_seconds = 45.0\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.ui.ending_soon_seconds(), 45.0);
}

#[test]
fn a_track_ending_threshold_above_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nending_soon_seconds = 200.0\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.ending_soon_seconds");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_track_ending_threshold_below_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nending_soon_seconds = 1.0\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.ending_soon_seconds");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_track_ending_threshold_that_is_read_by_hand_is_brought_into_the_range() {
    // The schema guards the file; the value of the struct is guarded
    // again, so that a value that came from somewhere else cannot make
    // the studio warn in the middle of a track.
    let mut settings = Settings::default();

    settings.ui.ending_soon_seconds = 1.0;
    assert_eq!(settings.ui.ending_soon_seconds(), ENDING_SOON_SECONDS_MIN);

    settings.ui.ending_soon_seconds = 500.0;
    assert_eq!(settings.ui.ending_soon_seconds(), ENDING_SOON_SECONDS_MAX);

    settings.ui.ending_soon_seconds = f32::NAN;
    assert_eq!(
        settings.ui.ending_soon_seconds(),
        ENDING_SOON_SECONDS_DEFAULT
    );
}

#[test]
fn the_range_of_the_track_ending_threshold_is_the_one_of_the_schema() {
    let schema = Schema::from_path(&shipped_schema_path()).expect("read schema");
    let document = read_settings_document(&shipped_defaults_path()).expect("read defaults");

    let violations = schema::validate_document(
        &document,
        &schema,
        "config/defaults.toml",
        ValidationMode::Complete,
    );

    assert!(violations.is_empty(), "unexpected: {violations:?}");
    assert_eq!(ENDING_SOON_SECONDS_MIN, 5.0);
    assert_eq!(ENDING_SOON_SECONDS_MAX, 120.0);
}

// ---------------------------------------------------------------------------
// The mode of the readout
// ---------------------------------------------------------------------------

#[test]
fn the_time_readout_starts_with_the_time_that_is_left() {
    let settings = Settings::default();

    assert!(settings.ui.time_remaining_mode);
    assert!(settings.ui.time_remaining_mode());
}

#[test]
fn the_shipped_defaults_ship_the_mode_of_the_readout() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert!(settings.ui.time_remaining_mode());
}

#[test]
fn a_user_file_can_change_the_mode_of_the_readout() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\ntime_remaining_mode = false\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert!(!settings.ui.time_remaining_mode());
}

// ---------------------------------------------------------------------------
// Backward compatibility
// ---------------------------------------------------------------------------

#[test]
fn a_settings_file_of_an_older_build_still_loads() {
    // A file without the two new keys must load: the keys fall back to
    // the built-in defaults, and the file of the user is not refused.
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(
        directory.path(),
        "[audio]\nbuffer_size = 256\n[library]\nbackup_count = 3\n",
    );

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.audio.buffer_size, 256);
    assert_eq!(settings.library.backup_count, 3);
    assert_eq!(settings.ui.ending_soon_seconds(), 30.0);
    assert!(settings.ui.time_remaining_mode());
}

#[test]
fn a_settings_file_of_an_older_build_round_trips_through_the_writer() {
    // The writer writes every key, so the file of the user grows; the
    // loader must read the grown file without a complaint.
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.ui.ending_soon_seconds = 45.0;
    settings.ui.time_remaining_mode = false;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");

    assert_eq!(reloaded.ui.ending_soon_seconds(), 45.0);
    assert!(!reloaded.ui.time_remaining_mode());
}
