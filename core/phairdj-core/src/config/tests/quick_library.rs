// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the state of the quick library of the studio.
//!
//! The quick library stands compact at the bottom of the studio, so that
//! the decks, the mixer and the library fit into the window without a
//! scroll.  A DJ who browses the crates and the tracks opens it; the
//! state is a setting of the user (`ui.quick_library_expanded`), so that
//! the next start of the application shows the quick library the way it
//! was left.
//!
//! The tests cover the default of the built-in settings, the default of
//! the shipped file, the file of the user, the refusal of a value of the
//! wrong type and the round trip through the writer.

use super::*;

// ---------------------------------------------------------------------------
// The state of the quick library
// ---------------------------------------------------------------------------

#[test]
fn the_quick_library_stands_compact_by_default() {
    let settings = Settings::default();

    assert!(!settings.ui.quick_library_expanded);
}

#[test]
fn the_shipped_defaults_ship_the_compact_quick_library() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert!(!settings.ui.quick_library_expanded);
}

#[test]
fn a_user_file_can_open_the_quick_library() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nquick_library_expanded = true\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert!(settings.ui.quick_library_expanded);
}

#[test]
fn a_state_of_the_quick_library_that_is_not_a_boolean_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nquick_library_expanded = \"yes\"\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.quick_library_expanded");
    assert_eq!(expected, "boolean");
}

#[test]
fn the_state_of_the_quick_library_survives_a_toml_round_trip() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.ui.quick_library_expanded = true;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");

    assert!(reloaded.ui.quick_library_expanded);
}

#[test]
fn the_state_of_the_quick_library_is_part_of_the_shipped_schema() {
    let schema = Schema::from_path(&shipped_schema_path()).expect("read schema");
    let document = read_settings_document(&shipped_defaults_path()).expect("read defaults");

    let violations = schema::validate_document(
        &document,
        &schema,
        "config/defaults.toml",
        ValidationMode::Complete,
    );
    assert!(
        violations.is_empty(),
        "the shipped defaults must match the schema: {violations:?}"
    );
}
