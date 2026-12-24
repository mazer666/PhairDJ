// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Tests of the settings loader, the path resolution and the diagnostics.

use super::*;

mod fallback_bpm;
mod paths;
mod version;

/// The file the shipped defaults live in.
fn shipped_defaults_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/defaults.toml")
}

/// The file the shipped schema lives in.
fn shipped_schema_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/schema.json")
}

/// A user settings file in a temporary directory.
fn user_file(directory: &Path, contents: &str) -> PathBuf {
    let path = directory.join("settings.toml");
    std::fs::write(&path, contents).expect("write user settings");
    path
}

#[test]
fn defaults_are_sensible() {
    let settings = Settings::load_with_user_file(None, Path::new("/nonexistent/user.toml"))
        .expect("load with no files");
    // Audio defaults.
    assert_eq!(settings.audio.sample_rate, 44_100);
    assert_eq!(settings.audio.buffer_size, 128);
    // Library defaults.
    assert!(!settings.library.follow_symlinks);
    assert_eq!(settings.library.backup_count, 7);
    // Privacy defaults: network OFF by default.
    assert!(!settings.lyrics.online_lookup);
    assert!(!settings.network.update_check);
}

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
fn save_and_reload_is_roundtrip() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");
    let mut settings = Settings::default();
    // Mutate a value.
    settings.audio.buffer_size = 512;
    settings.save_to(&path).expect("save");
    // Reload.
    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");
    assert_eq!(reloaded.audio.buffer_size, 512);
    assert_eq!(reloaded.audio.sample_rate, 44_100);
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

#[test]
fn load_without_a_defaults_file_uses_the_built_in_defaults() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("no-such-defaults.toml");
    let settings = Settings::load_with_user_file(Some(&missing), &missing).expect("load");
    assert_eq!(settings.audio.sample_rate, 44_100);
    assert_eq!(settings.library.backup_count, 7);
}

#[test]
fn load_applies_the_defaults_file_and_then_the_user_layer() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let defaults_path = directory.path().join("defaults.toml");
    let text = "[library]\nbackup_count = 3\n[ui]\ntarget_fps = 60\n";
    std::fs::write(&defaults_path, text).expect("write defaults");
    let user_path = user_file(directory.path(), "[ui]\ntarget_fps = 120\n");

    let settings = Settings::load_with_user_file(Some(&defaults_path), &user_path).expect("load");
    // The user file wins over the defaults file.
    assert_eq!(settings.ui.target_fps, 120);
    // The defaults file wins over the built-in defaults.
    assert_eq!(settings.library.backup_count, 3);
    // Keys nobody mentioned keep the built-in value.
    assert_eq!(settings.audio.sample_rate, 44_100);
}

#[test]
fn a_sparse_user_file_only_changes_the_keys_it_mentions() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[audio]\nbuffer_size = 512\n");

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");
    assert_eq!(settings.audio.buffer_size, 512);
    assert_eq!(settings.audio.sample_rate, 44_100);
    assert_eq!(settings.library.backup_count, 7);
    assert_eq!(settings.ui.default_mode, "classic");
    assert!(!settings.network.update_check);
}

#[test]
fn an_unknown_key_in_the_user_file_is_reported_with_its_name() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[library]\nbackup_counts = 3\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema {
        file,
        key,
        expected,
        found,
    } = &err
    else {
        panic!("expected a schema violation, got {err}");
    };
    assert!(
        file.contains("settings.toml"),
        "the file must be named: {err}"
    );
    assert_eq!(key, "library.backup_counts");
    assert!(expected.contains("known property"), "unexpected: {err}");
    assert!(found.contains("unknown property"), "unexpected: {err}");
}

#[test]
fn an_unknown_section_in_the_user_file_is_reported_with_its_name() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[nonsense]\nvalue = 3\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, found, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "nonsense");
    assert!(found.contains("unknown section"), "unexpected: {err}");
}

#[test]
fn a_broken_user_file_names_the_file_and_does_not_panic() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "this is not = = valid toml\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let message = err.to_string();
    assert!(message.contains("settings.toml"), "unexpected: {message}");
    assert!(
        message.contains("line"),
        "the position must be named: {message}"
    );
}

#[test]
fn a_value_of_the_wrong_type_names_the_key_and_the_expected_type() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[audio]\nbuffer_size = \"big\"\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema {
        key,
        expected,
        found,
        ..
    } = &err
    else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "audio.buffer_size");
    assert_eq!(expected, "integer");
    assert!(found.contains("string"), "unexpected: {err}");
}

#[test]
fn a_value_outside_the_schema_bounds_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[library]\nbackup_count = 99\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "library.backup_count");
    assert!(expected.contains("between"), "unexpected: {err}");
}

#[test]
fn the_shipped_defaults_file_loads_without_violations() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");
    assert_eq!(settings.audio.sample_rate, 44_100);
    assert_eq!(settings.audio.buffer_size, 128);
    assert_eq!(settings.library.backup_count, 7);
    assert_eq!(settings.library.stem_cache_gb, 50.0);
    assert_eq!(settings.stems.model, "htdemucs");
    assert_eq!(settings.lyrics.online_timeout_secs, 5);
    assert_eq!(settings.ui.target_fps, 60);
    assert!(!settings.network.update_check);
    // The shipped file lists one more ignore pattern than the built-in
    // default; the file wins.
    assert_eq!(settings.library.ignore_files.len(), 3);
}

#[test]
fn the_shipped_defaults_file_is_complete_against_the_shipped_schema() {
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

#[test]
fn the_settings_validate_against_the_shipped_schema() {
    let settings = Settings::default();
    settings
        .validate_against_schema(&shipped_schema_path())
        .expect("the built-in defaults must satisfy the schema");
}

#[test]
fn the_settings_fail_the_schema_when_a_value_is_out_of_range() {
    let mut settings = Settings::default();
    settings.library.backup_count = 99;
    let err = settings
        .validate_against_schema(&shipped_schema_path())
        .expect_err("must fail");
    let Error::Schema { key, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "library.backup_count");
}

#[test]
fn the_music_root_defaults_to_the_music_folder_of_the_home_directory() {
    let settings = Settings::default();
    assert_eq!(settings.library.music_root, "~/Music");
    let resolved = settings.resolved_music_root().expect("music root");
    assert_eq!(resolved.file_name().expect("file name"), "Music");
    assert!(
        !resolved.to_string_lossy().contains("~"),
        "the tilde must be expanded"
    );
}

#[test]
fn the_cache_root_is_empty_by_default_and_means_the_platform_directory() {
    let settings = Settings::default();
    assert!(settings.library.cache_root.is_empty());
    let resolved = settings.resolved_cache_root().expect("cache root");
    assert_eq!(resolved, library_cache_root().expect("cache root"));
}

#[test]
fn a_configured_cache_root_wins_over_the_platform_directory() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let cache = directory.path().join("stem-cache");
    let user_path = user_file(
        directory.path(),
        &format!("[library]\ncache_root = \"{}\"\n", cache.display()),
    );

    let configured = diagnostics::configured_cache_root_in(&user_path).expect("cache root");
    assert_eq!(configured, Some(cache));
}

#[test]
fn save_creates_the_missing_parent_directories() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory
        .path()
        .join("nested")
        .join("deeper")
        .join("settings.toml");
    let settings = Settings::default();
    settings.save_to(&path).expect("save");
    assert!(path.exists(), "settings file must be written");
}

#[test]
fn save_removes_its_temporary_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");
    let settings = Settings::default();
    settings.save_to(&path).expect("save");
    let temporary = path.with_extension("toml.tmp");
    assert!(
        !temporary.exists(),
        "the temporary file must be renamed away"
    );
}

#[test]
fn save_round_trips_all_sections() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");
    let mut settings = Settings::default();
    settings.audio.buffer_size = 1024;
    settings.library.backup_count = 2;
    settings.stems.stem_count = 6;
    settings.lyrics.online_lookup = true;
    settings.ui.default_mode = "stem".into();
    settings.network.update_check = true;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");
    assert_eq!(reloaded.audio.buffer_size, 1024);
    assert_eq!(reloaded.library.backup_count, 2);
    assert_eq!(reloaded.stems.stem_count, 6);
    assert!(reloaded.lyrics.online_lookup);
    assert_eq!(reloaded.ui.default_mode, "stem");
    assert!(reloaded.network.update_check);
}

#[cfg(unix)]
#[test]
fn save_writes_a_file_that_only_the_owner_can_read() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");
    let settings = Settings::default();
    settings.save_to(&path).expect("save");

    let mode = std::fs::metadata(&path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        mode, 0o600,
        "the settings file must not be readable by others"
    );
}

#[test]
fn settings_round_trip_through_json() {
    let settings = Settings::default();
    let json = serde_json::to_string(&settings).expect("serialise");
    let back: Settings = serde_json::from_str(&json).expect("deserialise");
    assert_eq!(back.audio.sample_rate, settings.audio.sample_rate);
    assert_eq!(back.library.ignore_files, settings.library.ignore_files);
    assert_eq!(back.ui.default_mode, settings.ui.default_mode);
}

#[test]
fn user_settings_path_points_at_settings_toml() {
    let path = user_settings_path().expect("user settings path");
    assert_eq!(path.file_name().expect("file name"), "settings.toml");
}

#[test]
fn a_file_of_the_user_configuration_lives_next_to_the_settings() {
    let path = user_config_file_path("midi_profile.json").expect("configuration file path");
    assert_eq!(path.file_name().expect("file name"), "midi_profile.json");

    let settings = user_settings_path().expect("user settings path");
    assert_eq!(
        path.parent(),
        settings.parent(),
        "the file must live in the directory of the settings"
    );
}

#[test]
fn a_file_of_the_user_configuration_may_not_leave_the_directory() {
    assert!(user_config_file_path("").is_err());
    assert!(user_config_file_path("../escape.json").is_err());
    assert!(user_config_file_path("nested/file.json").is_err());
}

#[test]
fn library_database_path_points_at_library_db() {
    let path = library_database_path().expect("library database path");
    assert_eq!(path.file_name().expect("file name"), "library.db");
}

#[test]
fn library_database_is_not_the_settings_file() {
    let settings = user_settings_path().expect("user settings path");
    let database = library_database_path().expect("library database path");
    assert_ne!(settings, database);
}

#[test]
fn the_library_cache_root_is_created() {
    let root = library_cache_root().expect("cache root");
    assert!(
        root.is_absolute(),
        "the cache root must be absolute: {root:?}"
    );
    assert!(root.exists(), "the cache root must exist: {root:?}");
}

#[test]
fn the_diagnostics_report_every_directory() {
    let report = diagnostics().expect("diagnostics");
    assert_eq!(report.directories.len(), 3);
    assert!(report
        .directories
        .iter()
        .any(|entry| entry.purpose == DirectoryPurpose::Settings));
    assert!(report
        .directories
        .iter()
        .any(|entry| entry.purpose == DirectoryPurpose::Library));
    assert!(report
        .directories
        .iter()
        .any(|entry| entry.purpose == DirectoryPurpose::Cache));
}

#[test]
fn the_resolved_diagnostics_directories_exist() {
    let report = diagnostics().expect("diagnostics");
    for entry in &report.directories {
        assert!(entry.exists, "the directory must exist: {entry:?}");
        assert!(
            entry.path.is_absolute(),
            "the path must be absolute: {entry:?}"
        );
    }
    assert!(report.user_config_dir.exists());
    assert!(report.user_data_dir.exists());
    assert!(report.cache_root.exists());
}

#[test]
fn the_diagnostics_permissions_are_octal_text() {
    let report = diagnostics().expect("diagnostics");
    for entry in &report.directories {
        assert_eq!(
            entry.permissions.len(),
            4,
            "the permissions must be four octal digits: {entry:?}"
        );
        assert!(
            entry
                .permissions
                .chars()
                .all(|character| character.is_ascii_digit()),
            "the permissions must be octal text: {entry:?}"
        );
    }
}

#[test]
fn the_settings_path_lies_inside_the_user_config_directory() {
    let report = diagnostics().expect("diagnostics");
    assert!(report.settings_path.starts_with(&report.user_config_dir));
    assert_eq!(
        report.settings_path.file_name().expect("file name"),
        "settings.toml"
    );
}

#[test]
fn the_library_path_lies_inside_the_user_data_directory() {
    let report = diagnostics().expect("diagnostics");
    assert!(report
        .library_database_path
        .starts_with(&report.user_data_dir));
    assert_eq!(
        report.library_database_path.file_name().expect("file name"),
        "library.db"
    );
}

#[test]
fn the_diagnostics_use_the_platform_directories() {
    let dirs = directories::ProjectDirs::from("io", "PhairDJ", "PhairDJ").expect("dirs");
    let report = diagnostics().expect("diagnostics");
    assert_eq!(report.user_config_dir, dirs.config_local_dir());
    assert_eq!(report.user_data_dir, dirs.data_local_dir());
    assert_eq!(report.cache_root, dirs.cache_dir());
}

#[test]
fn the_config_loader_still_provides_the_user_path() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let defaults_path = directory.path().join("defaults.toml");
    std::fs::write(&defaults_path, "[library]\nbackup_count = 3\n").expect("write defaults");

    let config = Config::load(Some(&defaults_path)).expect("load");
    assert_eq!(
        config.user_path,
        user_settings_path().expect("user settings path")
    );
    assert_eq!(config.settings.library.backup_count, 3);
}

#[test]
fn a_symbolic_link_in_the_place_of_a_data_file_is_refused() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let target = directory.path().join("target.txt");
    std::fs::write(&target, "original").expect("write target");
    let link = directory.path().join("settings.toml");
    std::os::unix::fs::symlink(&target, &link).expect("create symlink");

    let error = crate::config::ensure_private_file(&link).expect_err("the link must be refused");

    assert!(
        error.to_string().contains("symbolic link"),
        "the error must name the cause: {error}"
    );
    assert_eq!(
        std::fs::read_to_string(&target).expect("read target"),
        "original",
        "the target of the link must not be written through"
    );
}
