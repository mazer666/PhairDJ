// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the merge of the layers of the settings.
//!
//! The settings live in two layers: the shipped defaults and the file of
//! the user.  The merge takes the keys of the user over the keys of the
//! layer below, and leaves every other key alone.
//!
//! The tests cover the precedence of the layers, the sections the user
//! did not mention, the lists that are replaced instead of appended, and
//! the documents that are refused.

use super::*;

#[test]
fn user_override_merges_correctly() {
    let user_toml = r#"
[audio]
buffer_size = 256
"#;
    let mut settings = Settings::default();
    merge_user_overrides(&mut settings, user_toml).expect("merge");
    // User value wins.
    assert_eq!(settings.audio.buffer_size, 256);
    // Unchanged field keeps default.
    assert_eq!(settings.audio.sample_rate, 44_100);
}

#[test]
fn merge_keeps_the_other_sections_untouched() {
    let mut settings = Settings::default();
    merge_user_overrides(&mut settings, "[audio]\nbuffer_size = 256\n").expect("merge");
    assert_eq!(settings.audio.buffer_size, 256);
    // Sections that the user did not mention keep their defaults.
    assert_eq!(settings.library.backup_count, 7);
    assert_eq!(settings.ui.target_fps, 60);
    assert_eq!(settings.stems.model, "htdemucs");
}

#[test]
fn merge_overrides_values_in_every_section() {
    let user_toml = r#"
[audio]
sample_rate = 48000
[library]
backup_count = 3
[stems]
stem_count = 6
[lyrics]
online_timeout_secs = 30
[ui]
target_fps = 120
[network]
update_check = true
"#;
    let mut settings = Settings::default();
    merge_user_overrides(&mut settings, user_toml).expect("merge");
    assert_eq!(settings.audio.sample_rate, 48_000);
    assert_eq!(settings.library.backup_count, 3);
    assert_eq!(settings.stems.stem_count, 6);
    assert_eq!(settings.lyrics.online_timeout_secs, 30);
    assert_eq!(settings.ui.target_fps, 120);
    assert!(settings.network.update_check);
    // Untouched fields of the same sections keep their defaults.
    assert_eq!(settings.audio.buffer_size, 128);
    assert_eq!(settings.stems.max_parallel_jobs, 0);
}

#[test]
fn merge_with_an_empty_document_keeps_the_defaults() {
    let mut settings = Settings::default();
    merge_user_overrides(&mut settings, "").expect("merge");
    assert_eq!(settings.audio.sample_rate, 44_100);
    assert_eq!(settings.library.backup_count, 7);
}

#[test]
fn merge_rejects_invalid_toml() {
    let mut settings = Settings::default();
    let err = merge_user_overrides(&mut settings, "not = = toml").expect_err("must fail");
    assert!(matches!(err, Error::Toml(_)));
}

#[test]
fn merge_rejects_a_value_of_the_wrong_type() {
    let mut settings = Settings::default();
    let err = merge_user_overrides(&mut settings, "[audio]\nbuffer_size = \"big\"\n")
        .expect_err("must fail");
    assert!(matches!(err, Error::Toml(_)));
}

#[test]
fn merge_replaces_lists_instead_of_appending_them() {
    let mut settings = Settings::default();
    merge_user_overrides(&mut settings, "[library]\nignore_files = [\"*.tmp\"]\n").expect("merge");
    assert_eq!(settings.library.ignore_files, vec!["*.tmp".to_string()]);
}
