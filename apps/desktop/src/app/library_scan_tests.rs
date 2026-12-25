// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the scan of the music folders.
//!
//! The library of a DJ can have more than one folder (Wave 51): the
//! scan reads every folder of the library and adds the results up into
//! one report.  A folder that does not exist is reported as a failure
//! and does not stop the other folders.

use super::tests::temp_paths;
use super::*;

/// The paths of a start-up in a temporary directory.
fn paths_of(directory: &std::path::Path) -> BootstrapPaths {
    temp_paths(directory)
}

#[test]
fn a_scan_of_two_music_folders_imports_the_tracks_of_both() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let first = directory.path().join("first");
    let second = directory.path().join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    std::fs::write(first.join("one.wav"), b"RIFFfake").unwrap();
    std::fs::write(second.join("two.wav"), b"RIFFfake2").unwrap();

    let report = scan_music_folders(&paths.library_db, &[first, second], &ScanOptions::default())
        .expect("the scan runs");
    assert_eq!(report.imported, 2, "both folders are scanned");
    assert!(report.failed.is_empty());
}

#[test]
fn a_missing_folder_does_not_stop_the_scan_of_the_other_folders() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let music = directory.path().join("music");
    let missing = directory.path().join("nowhere");
    std::fs::create_dir_all(&music).unwrap();
    std::fs::write(music.join("one.wav"), b"RIFFfake").unwrap();

    let report = scan_music_folders(
        &paths.library_db,
        &[missing.clone(), music.clone()],
        &ScanOptions::default(),
    )
    .expect("the scan runs");
    assert_eq!(report.imported, 1, "the folder that exists is scanned");
    assert_eq!(report.failed.len(), 1, "the missing folder is reported");
    assert_eq!(report.failed[0].0, missing);
}

#[test]
fn a_scan_without_a_folder_that_exists_fails() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let missing = directory.path().join("nowhere");

    let error = scan_music_folders(&paths.library_db, &[missing], &ScanOptions::default())
        .expect_err("the scan fails");
    assert!(error.contains("nowhere"), "{error}");
}
