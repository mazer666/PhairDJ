// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The API contract of the configuration module.
//!
//! The desktop application is written against these names.  This test does
//! not check a behaviour but the shape of the API: when a signature changes,
//! the crate does not compile any more.

use std::path::{Path, PathBuf};

use phairdj_core::config::{
    diagnostics, library_cache_root, library_database_path, user_settings_path, Diagnostics,
    DirectoryPurpose, ResolvedDirectory, Settings,
};
use phairdj_core::Result;

#[test]
fn the_public_functions_keep_their_signatures() {
    let _: fn() -> Result<Diagnostics> = diagnostics;
    let _: fn() -> Result<PathBuf> = library_cache_root;
    let _: fn() -> Result<PathBuf> = user_settings_path;
    let _: fn() -> Result<PathBuf> = library_database_path;
    let _: fn(Option<&Path>) -> Result<Settings> = Settings::load;
    let _: fn(&Settings) -> Result<()> = Settings::save;
    let _: fn(&Settings, &Path) -> Result<()> = Settings::validate_against_schema;
}

#[test]
fn the_diagnostics_carry_the_documented_fields() {
    let report = Diagnostics {
        settings_path: PathBuf::from("/tmp/settings.toml"),
        library_database_path: PathBuf::from("/tmp/library.db"),
        cache_root: PathBuf::from("/tmp/cache"),
        user_config_dir: PathBuf::from("/tmp/config"),
        user_data_dir: PathBuf::from("/tmp/data"),
        directories: vec![ResolvedDirectory {
            purpose: DirectoryPurpose::Settings,
            path: PathBuf::from("/tmp/config"),
            exists: true,
            permissions: String::from("0700"),
        }],
    };

    assert_eq!(report.directories.len(), 1);
    assert_eq!(report.directories[0].purpose, DirectoryPurpose::Settings);
    assert_eq!(report.directories[0].permissions, "0700");
    assert!(report.directories[0].exists);
}

#[test]
fn the_diagnostics_of_the_running_system_are_complete() {
    let report = diagnostics().expect("diagnostics");
    assert!(report.settings_path.ends_with("settings.toml"));
    assert!(report.library_database_path.ends_with("library.db"));
    assert!(report.cache_root.is_absolute());
    assert!(report.user_config_dir.is_absolute());
    assert!(report.user_data_dir.is_absolute());
    assert_eq!(report.directories.len(), 3);
}
