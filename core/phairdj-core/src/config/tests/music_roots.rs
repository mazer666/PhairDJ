// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the music folders of the library.
//!
//! The library reads its music from one folder, the music root, and from
//! the other folders the DJ added with the native dialog (Wave 51).
//! The tests cover the list of the folders, the addition of a folder,
//! the removal of a folder and the round trip through the file of the
//! user.

use std::path::{Path, PathBuf};

use super::*;

/// The folders of a library that has no other folder.
fn library() -> LibrarySettings {
    LibrarySettings {
        music_root: String::from("/music/main"),
        ..LibrarySettings::default()
    }
}

#[test]
fn the_other_folders_are_empty_by_default() {
    let settings = Settings::default();
    assert!(settings.library.music_roots.is_empty());
    assert_eq!(
        settings.library.all_music_roots(),
        vec![PathBuf::from("~/Music")]
    );
}

#[test]
fn the_folders_of_the_library_are_the_root_and_the_list() {
    let mut settings = library();
    settings.music_roots = vec![PathBuf::from("/music/second")];

    assert_eq!(
        settings.all_music_roots(),
        vec![PathBuf::from("/music/main"), PathBuf::from("/music/second")]
    );
}

#[test]
fn a_folder_that_is_named_twice_is_listed_once() {
    let mut settings = library();
    settings.music_roots = vec![
        PathBuf::from("/music/second"),
        PathBuf::from("/music/second"),
    ];

    assert_eq!(
        settings.all_music_roots(),
        vec![PathBuf::from("/music/main"), PathBuf::from("/music/second")]
    );
}

#[test]
fn a_folder_is_added_to_the_list() {
    let mut settings = library();
    assert!(settings.add_music_root(Path::new("/music/second")));
    assert_eq!(
        settings.music_roots,
        vec![PathBuf::from("/music/second")],
        "the folder joins the list of the other folders"
    );
    assert_eq!(
        settings.music_root, "/music/main",
        "the root stays as it is"
    );
}

#[test]
fn a_folder_becomes_the_root_when_no_root_is_set() {
    let mut settings = LibrarySettings {
        music_root: String::new(),
        ..LibrarySettings::default()
    };
    assert!(settings.add_music_root(Path::new("/music/first")));
    assert_eq!(settings.music_root, "/music/first");
    assert!(settings.music_roots.is_empty());
}

#[test]
fn a_folder_that_is_already_configured_is_not_added_twice() {
    let mut settings = library();
    assert!(!settings.add_music_root(Path::new("/music/main")));
    assert!(!settings.add_music_root(Path::new("/music/main")));
    assert!(settings.music_roots.is_empty());
}

#[test]
fn a_folder_is_removed_from_the_list() {
    let mut settings = library();
    settings.music_roots = vec![PathBuf::from("/music/second")];

    assert!(settings.remove_music_root(Path::new("/music/second")));
    assert!(settings.music_roots.is_empty());
    assert_eq!(settings.music_root, "/music/main");
}

#[test]
fn the_root_is_removed_when_it_is_the_folder_of_the_dj() {
    let mut settings = library();
    assert!(settings.remove_music_root(Path::new("/music/main")));
    assert_eq!(settings.music_root, "");
}

#[test]
fn the_folders_survive_the_round_trip_through_the_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.library.music_root = String::from("/music/main");
    settings.library.music_roots = vec![PathBuf::from("/music/second")];
    settings.save_to(&path).expect("the settings are written");

    let loaded = Settings::load_with_user_file(None, &path).expect("the settings are read");
    assert_eq!(loaded.library.music_root, "/music/main");
    assert_eq!(
        loaded.library.music_roots,
        vec![PathBuf::from("/music/second")]
    );
    assert_eq!(
        loaded.library.all_music_roots(),
        vec![PathBuf::from("/music/main"), PathBuf::from("/music/second")]
    );
}

#[test]
fn the_folders_of_the_user_are_merged_into_the_defaults() {
    let mut settings = Settings::default();
    merge_user_overrides(
        &mut settings,
        "[library]\nmusic_roots = [\"/music/second\"]\n",
    )
    .expect("merge");

    assert_eq!(
        settings.library.music_roots,
        vec![PathBuf::from("/music/second")]
    );
    assert_eq!(settings.library.music_root, "~/Music");
}

#[test]
fn the_shipped_defaults_name_the_other_folders() {
    let settings = Settings::load_with_user_file(
        Some(&shipped_defaults_path()),
        Path::new("/nonexistent/user.toml"),
    )
    .expect("the shipped defaults are read");

    assert!(settings.library.music_roots.is_empty());
    assert_eq!(settings.library.music_root, "~/Music");
}

#[test]
fn the_folders_of_the_library_match_the_shipped_schema() {
    let settings = Settings::default();
    settings
        .validate_against_schema(&shipped_schema_path())
        .expect("the settings match the schema");
}
