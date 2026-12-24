// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/tests/fallback_bpm.rs — the tests of the fallback tempo.
//!
//! The tempo the studio assumes when a track has no analysed tempo is a
//! setting of the product: the tests cover the default of the shipped
//! file, the range the loader accepts and the range the studio uses
//! afterwards.

use super::*;
// ---------------------------------------------------------------------------
// The fallback tempo
// ---------------------------------------------------------------------------

#[test]
fn the_fallback_tempo_is_120_bpm_by_default() {
    let settings = Settings::default();

    assert_eq!(settings.audio.default_fallback_bpm, 120.0);
    assert_eq!(settings.audio.fallback_bpm(), 120.0);
}

#[test]
fn the_shipped_defaults_ship_the_fallback_tempo() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert_eq!(settings.audio.fallback_bpm(), 120.0);
}

#[test]
fn a_user_file_can_change_the_fallback_tempo() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[audio]\ndefault_fallback_bpm = 128.5\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.audio.fallback_bpm(), 128.5);
}

#[test]
fn a_fallback_tempo_outside_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[audio]\ndefault_fallback_bpm = 300.0\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "audio.default_fallback_bpm");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_fallback_tempo_below_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[audio]\ndefault_fallback_bpm = 10.0\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "audio.default_fallback_bpm");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn a_fallback_tempo_that_is_read_by_hand_is_brought_into_the_range() {
    // The schema guards the file; the value of the struct is guarded
    // again, so that a value that came from somewhere else cannot make
    // the studio calculate with an impossible tempo.
    let mut settings = Settings::default();

    settings.audio.default_fallback_bpm = 10.0;
    assert_eq!(settings.audio.fallback_bpm(), FALLBACK_BPM_MIN);

    settings.audio.default_fallback_bpm = 400.0;
    assert_eq!(settings.audio.fallback_bpm(), FALLBACK_BPM_MAX);

    settings.audio.default_fallback_bpm = f32::NAN;
    assert_eq!(settings.audio.fallback_bpm(), FALLBACK_BPM_DEFAULT);
}

#[test]
fn the_range_of_the_fallback_tempo_is_the_one_of_the_schema() {
    let schema = Schema::from_path(&shipped_schema_path()).expect("read schema");
    let document = read_settings_document(&shipped_defaults_path()).expect("read defaults");

    let violations = schema::validate_document(
        &document,
        &schema,
        "config/defaults.toml",
        ValidationMode::Complete,
    );

    assert!(violations.is_empty(), "unexpected: {violations:?}");
    assert_eq!(FALLBACK_BPM_MIN, 40.0);
    assert_eq!(FALLBACK_BPM_MAX, 240.0);
}
