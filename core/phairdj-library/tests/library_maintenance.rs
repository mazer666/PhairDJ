// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the backup and the integrity check
//! (LIB-007, AC-M1-07).

mod common;

use common::wav_file;
use phairdj_library::{scan_folder, Library, ScanOptions, Track};

/// A library with two scanned tracks.
fn library_with_tracks() -> (tempfile::TempDir, Library) {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    let folder = music.join("alpha");
    std::fs::create_dir_all(&folder).expect("create folder");
    wav_file(&folder, "one.wav", 440.0);
    wav_file(&folder, "two.wav", 880.0);
    scan_folder(&library, &music, &ScanOptions::default()).expect("scan");
    (dir, library)
}

#[test]
fn a_backup_contains_the_same_tracks() {
    let (dir, library) = library_with_tracks();
    let destination = dir.path().join("backup.db");

    let written = library.backup(&destination).expect("backup");

    assert_eq!(written, destination);
    let copy = Library::open(&destination).expect("open backup");
    assert_eq!(
        copy.count().expect("count"),
        library.count().expect("count")
    );
    let paths: Vec<String> = copy
        .recent(10)
        .expect("recent")
        .into_iter()
        .map(|track| track.path)
        .collect();
    assert_eq!(paths.len(), 2);
}

#[test]
fn a_backup_is_a_snapshot_of_the_moment_of_the_backup() {
    let (dir, library) = library_with_tracks();
    let destination = dir.path().join("backup.db");
    library.backup(&destination).expect("backup");

    // A track that is added afterwards is not part of the snapshot.
    library
        .insert_track(&Track::new_from_path("/music/added-afterwards.flac"))
        .expect("insert");

    let copy = Library::open(&destination).expect("open backup");
    assert_eq!(copy.count().expect("count"), 2);
    assert_eq!(library.count().expect("count"), 3);
}

#[test]
fn a_backup_replaces_an_existing_file() {
    let (dir, library) = library_with_tracks();
    let destination = dir.path().join("backup.db");
    std::fs::write(&destination, b"an old snapshot").expect("write");

    library.backup(&destination).expect("backup");

    let copy = Library::open(&destination).expect("open backup");
    assert_eq!(copy.count().expect("count"), 2);
}

#[test]
fn a_backup_can_be_restored() {
    let (dir, library) = library_with_tracks();
    let destination = dir.path().join("backup.db");
    let path = library.path().to_path_buf();
    library.backup(&destination).expect("backup");

    // The library loses a row, the snapshot brings it back.
    library
        .delete(library.recent(10).expect("recent")[0].id)
        .expect("delete");
    assert_eq!(library.count().expect("count"), 1);
    drop(library);

    std::fs::copy(&destination, &path).expect("restore");
    let restored = Library::open(&path).expect("open");
    assert_eq!(restored.count().expect("count"), 2);
}

#[test]
fn the_integrity_check_reports_an_intact_database_as_ok() {
    let (_dir, library) = library_with_tracks();

    let report = library.integrity_check().expect("integrity check");

    assert!(report.ok, "unexpected issues: {:?}", report.issues);
    assert!(report.issues.is_empty());
    assert!(report.checked_at_unix_ms > 0);
}

#[test]
fn the_integrity_check_reports_a_damaged_database() {
    let (dir, library) = library_with_tracks();
    drop(library);

    // Damage the middle of the file: the header stays intact, so the
    // database can still be opened, but the pages are broken.
    let path = dir.path().join("library.db");
    let mut bytes = std::fs::read(&path).expect("read");
    assert!(bytes.len() > 4096, "the database must have pages");
    for byte in bytes.iter_mut().skip(4096) {
        *byte = 0x5a;
    }
    std::fs::write(&path, &bytes).expect("write");

    let damaged = Library::open(&path);
    match damaged {
        Ok(library) => {
            let report = library.integrity_check().expect("integrity check");
            assert!(!report.ok, "the damage must be reported");
            assert!(!report.issues.is_empty());
        }
        Err(error) => {
            // A database that cannot be opened at all is a valid outcome.
            assert!(error.to_string().contains("database error"));
        }
    }
}

#[test]
fn missing_files_are_reported_without_deleting_rows() {
    let (dir, library) = library_with_tracks();
    let music = dir.path().join("music");
    std::fs::remove_file(music.join("alpha").join("one.wav")).expect("remove");

    let report = library.missing_files().expect("check");

    assert_eq!(report.checked, 2);
    assert_eq!(report.missing.len(), 1);
    assert!(report.missing[0].ends_with("one.wav"));
    assert_eq!(library.count().expect("count"), 2);
}
