// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/tests/timing.rs — the tests of the timing thresholds of the
//! interface.
//!
//! Two thresholds belong to the shell and not to the audio path: the
//! window of the double click and the wait of the faders.  The tests
//! cover the default of the shipped file, the range the loader accepts,
//! the round trip through the writer and the backward compatibility with
//! the settings files of the older builds.

use super::*;

// ---------------------------------------------------------------------------
// The window of the double click
// ---------------------------------------------------------------------------

#[test]
fn the_double_click_window_is_four_hundred_milliseconds_by_default() {
    let settings = Settings::default();

    assert_eq!(settings.ui.double_click_ms, 400);
    assert_eq!(settings.ui.double_click_ms(), 400);
}

#[test]
fn the_shipped_defaults_ship_the_double_click_window() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert_eq!(settings.ui.double_click_ms(), 400);
}

#[test]
fn a_user_file_can_change_the_double_click_window() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\ndouble_click_ms = 250\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.ui.double_click_ms(), 250);
}

#[test]
fn a_double_click_window_above_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\ndouble_click_ms = 5000\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.double_click_ms");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_double_click_window_below_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\ndouble_click_ms = 10\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.double_click_ms");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_double_click_window_that_is_read_by_hand_is_brought_into_the_range() {
    // The schema guards the file; the value of the struct is guarded
    // again, so that a value that came from somewhere else cannot judge
    // a click against a window the interface cannot use.
    let mut settings = Settings::default();

    settings.ui.double_click_ms = 10;
    assert_eq!(settings.ui.double_click_ms(), 150);

    settings.ui.double_click_ms = 5000;
    assert_eq!(settings.ui.double_click_ms(), 1000);
}

#[test]
fn the_double_click_window_survives_a_toml_round_trip() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.ui.double_click_ms = 600;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");

    assert_eq!(reloaded.ui.double_click_ms(), 600);
}

// ---------------------------------------------------------------------------
// The wait of the faders
// ---------------------------------------------------------------------------

#[test]
fn the_wait_of_the_faders_is_five_hundred_milliseconds_by_default() {
    let settings = Settings::default();

    assert_eq!(settings.mixer.save_debounce_ms, 500);
    assert_eq!(settings.mixer.save_debounce_ms(), 500);
}

#[test]
fn the_shipped_defaults_ship_the_wait_of_the_faders() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert_eq!(settings.mixer.save_debounce_ms(), 500);
}

#[test]
fn a_user_file_can_change_the_wait_of_the_faders() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[mixer]\nsave_debounce_ms = 1000\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.mixer.save_debounce_ms(), 1000);
}

#[test]
fn a_wait_of_the_faders_above_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[mixer]\nsave_debounce_ms = 9000\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "mixer.save_debounce_ms");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_wait_of_the_faders_below_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[mixer]\nsave_debounce_ms = 10\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "mixer.save_debounce_ms");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_wait_of_the_faders_that_is_read_by_hand_is_brought_into_the_range() {
    let mut settings = Settings::default();

    settings.mixer.save_debounce_ms = 10;
    assert_eq!(settings.mixer.save_debounce_ms(), 100);

    settings.mixer.save_debounce_ms = 9000;
    assert_eq!(settings.mixer.save_debounce_ms(), 5000);
}

#[test]
fn the_wait_of_the_faders_survives_a_toml_round_trip() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.mixer.save_debounce_ms = 1200;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");

    assert_eq!(reloaded.mixer.save_debounce_ms(), 1200);
}

// ---------------------------------------------------------------------------
// The schema and the shipped file
// ---------------------------------------------------------------------------

#[test]
fn the_range_of_the_thresholds_is_the_one_of_the_schema() {
    let schema = Schema::from_path(&shipped_schema_path()).expect("read schema");
    let document = read_settings_document(&shipped_defaults_path()).expect("read defaults");

    let violations = schema::validate_document(
        &document,
        &schema,
        "config/defaults.toml",
        ValidationMode::Complete,
    );

    assert!(violations.is_empty(), "unexpected: {violations:?}");
    assert_eq!(DOUBLE_CLICK_MS_MIN, 150);
    assert_eq!(DOUBLE_CLICK_MS_MAX, 1000);
    assert_eq!(SAVE_DEBOUNCE_MS_MIN, 100);
    assert_eq!(SAVE_DEBOUNCE_MS_MAX, 5000);
}

#[test]
fn the_thresholds_of_the_shell_are_the_thresholds_of_the_core() {
    // The shell must not name a window of its own: the thresholds live
    // in the core and are read from there.
    assert_eq!(DOUBLE_CLICK_MS_DEFAULT, 400);
    assert_eq!(SAVE_DEBOUNCE_MS_DEFAULT, 500);
    assert_eq!(
        double_click_window(DOUBLE_CLICK_MS_DEFAULT),
        std::time::Duration::from_millis(400)
    );
    assert_eq!(
        save_debounce(SAVE_DEBOUNCE_MS_DEFAULT),
        std::time::Duration::from_millis(500)
    );
}

#[test]
fn a_settings_file_of_an_older_build_still_loads() {
    // A file without the two new keys must load: the keys fall back to
    // the built-in defaults, and the file of the user is not refused.
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[audio]\nbuffer_size = 256\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.audio.buffer_size, 256);
    assert_eq!(settings.ui.double_click_ms(), 400);
    assert_eq!(settings.mixer.save_debounce_ms(), 500);
}
