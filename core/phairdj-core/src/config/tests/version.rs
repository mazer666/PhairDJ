// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Tests of the schema version of the settings file.
//!
//! A settings file that carries an unknown version is refused by name: the
//! loader never guesses how to migrate an unknown schema.

use super::super::*;

#[test]
fn a_settings_file_with_an_unknown_schema_version_is_refused() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");
    std::fs::write(
        &path,
        "schema_version = 99
",
    )
    .expect("write settings");

    let error =
        Settings::load_with_user_file(None, &path).expect_err("the version must be refused");

    assert!(
        error.to_string().contains("schema version 99"),
        "the error must name the version: {error}"
    );
}

#[test]
fn a_settings_file_with_the_current_schema_version_is_accepted() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");
    std::fs::write(
        &path,
        format!(
            "schema_version = {CURRENT_SCHEMA_VERSION}
[audio]
buffer_size = 256
"
        ),
    )
    .expect("write settings");

    let settings = Settings::load_with_user_file(None, &path).expect("the file must load");

    assert_eq!(settings.schema_version, CURRENT_SCHEMA_VERSION);
    assert_eq!(settings.audio.buffer_size, 256);
}
