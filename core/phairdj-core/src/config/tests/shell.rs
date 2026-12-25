// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/tests/shell.rs — the tests of the numbers of the shell.
//!
//! Two numbers of the studio are settings of the user and live in the
//! core: the interval of the tick that reads the engine and the limit
//! of the quick library that stands next to the decks.  The tests cover
//! the default of the shipped file, the range the loader accepts, the
//! round trip through the writer and the backward compatibility with
//! the settings files of the older builds.

use super::*;

// ---------------------------------------------------------------------------
// The tick of the studio
// ---------------------------------------------------------------------------

#[test]
fn the_tick_of_the_studio_is_thirty_three_milliseconds_by_default() {
    let settings = Settings::default();

    assert_eq!(settings.ui.studio_tick_ms, 33);
    assert_eq!(settings.ui.studio_tick_ms(), 33);
    assert_eq!(
        settings.ui.studio_tick_interval(),
        std::time::Duration::from_millis(33)
    );
}

#[test]
fn the_shipped_defaults_ship_the_tick_of_the_studio() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert_eq!(settings.ui.studio_tick_ms(), 33);
}

#[test]
fn a_user_file_can_change_the_tick_of_the_studio() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nstudio_tick_ms = 50\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.ui.studio_tick_ms(), 50);
}

#[test]
fn a_tick_of_the_studio_above_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nstudio_tick_ms = 500\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.studio_tick_ms");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_tick_of_the_studio_below_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nstudio_tick_ms = 5\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.studio_tick_ms");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_tick_of_the_studio_that_is_read_by_hand_is_brought_into_the_range() {
    let mut settings = Settings::default();

    settings.ui.studio_tick_ms = 5;
    assert_eq!(settings.ui.studio_tick_ms(), 16);

    settings.ui.studio_tick_ms = 900;
    assert_eq!(settings.ui.studio_tick_ms(), 200);
}

#[test]
fn the_tick_of_the_studio_survives_a_toml_round_trip() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.ui.studio_tick_ms = 50;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");

    assert_eq!(reloaded.ui.studio_tick_ms(), 50);
}

// ---------------------------------------------------------------------------
// The limit of the quick library
// ---------------------------------------------------------------------------

#[test]
fn the_quick_library_shows_sixty_tracks_by_default() {
    let settings = Settings::default();

    assert_eq!(settings.ui.quick_library_limit, 60);
    assert_eq!(settings.ui.quick_library_limit(), 60);
}

#[test]
fn the_shipped_defaults_ship_the_limit_of_the_quick_library() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert_eq!(settings.ui.quick_library_limit(), 60);
}

#[test]
fn a_user_file_can_change_the_limit_of_the_quick_library() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nquick_library_limit = 120\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.ui.quick_library_limit(), 120);
}

#[test]
fn a_limit_of_the_quick_library_above_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nquick_library_limit = 900\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.quick_library_limit");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_limit_of_the_quick_library_below_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nquick_library_limit = 2\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.quick_library_limit");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_limit_of_the_quick_library_that_is_read_by_hand_is_brought_into_the_range() {
    let mut settings = Settings::default();

    settings.ui.quick_library_limit = 2;
    assert_eq!(settings.ui.quick_library_limit(), 10);

    settings.ui.quick_library_limit = 900;
    assert_eq!(settings.ui.quick_library_limit(), 500);
}

#[test]
fn the_limit_of_the_quick_library_survives_a_toml_round_trip() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.ui.quick_library_limit = 120;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");

    assert_eq!(reloaded.ui.quick_library_limit(), 120);
}

// ---------------------------------------------------------------------------
// The schema and the shipped file
// ---------------------------------------------------------------------------

#[test]
fn the_range_of_the_numbers_of_the_shell_is_the_one_of_the_schema() {
    let schema = Schema::from_path(&shipped_schema_path()).expect("read schema");
    let document = read_settings_document(&shipped_defaults_path()).expect("read defaults");

    let violations = schema::validate_document(
        &document,
        &schema,
        "config/defaults.toml",
        ValidationMode::Complete,
    );

    assert!(violations.is_empty(), "unexpected: {violations:?}");
    assert_eq!(STUDIO_TICK_MS_MIN, 16);
    assert_eq!(STUDIO_TICK_MS_MAX, 200);
    assert_eq!(QUICK_LIBRARY_LIMIT_MIN, 10);
    assert_eq!(QUICK_LIBRARY_LIMIT_MAX, 500);
}

#[test]
fn the_numbers_of_the_shell_are_the_numbers_of_the_core() {
    // The shell must not name a number of its own: the values live in
    // the core and are read from there.
    assert_eq!(STUDIO_TICK_MS_DEFAULT, 33);
    assert_eq!(QUICK_LIBRARY_LIMIT_DEFAULT, 60);
    assert_eq!(
        studio_tick_interval(STUDIO_TICK_MS_DEFAULT),
        std::time::Duration::from_millis(33)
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
    assert_eq!(settings.ui.studio_tick_ms(), 33);
    assert_eq!(settings.ui.quick_library_limit(), 60);
}
