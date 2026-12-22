// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the folder scan and the import (AC-M1-02).

mod common;

use std::path::Path;

use common::wav_file;
use phairdj_library::{import_file, scan_folder, ScanOptions};

/// A music folder with `count` WAV files in `artist` sub folders.
fn music_folder(root: &Path, artists: &[(&str, usize)]) {
    for (artist_index, (artist, count)) in artists.iter().enumerate() {
        let directory = root.join(artist);
        std::fs::create_dir_all(&directory).expect("create artist folder");
        for index in 0..*count {
            // Every file gets its own tone, so every file has its own
            // content hash.
            let frequency = 220.0 + (artist_index * 10 + index) as f32 * 55.0;
            wav_file(&directory, &format!("track-{index}.wav"), frequency);
        }
    }
}

#[test]
fn a_scan_of_five_files_imports_five_rows() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    music_folder(&music, &[("alpha", 3), ("beta", 2)]);

    let report = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    assert_eq!(report.imported, 5);
    assert_eq!(report.duplicates, 0);
    assert_eq!(report.skipped, 0);
    assert!(report.failed.is_empty());
    assert_eq!(library.count().expect("count"), 5);
}

#[test]
fn a_second_scan_imports_nothing_and_reports_duplicates() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    music_folder(&music, &[("alpha", 3)]);

    let first = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");
    let second = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    assert_eq!(first.imported, 3);
    assert_eq!(second.imported, 0);
    assert_eq!(second.duplicates, 3);
    assert_eq!(library.count().expect("count"), 3);
}

#[test]
fn a_scan_never_touches_the_audio_files() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    let file = wav_file(&music, "track.wav", 440.0);
    let before = std::fs::read(&file).expect("read");
    let modified_before = std::fs::metadata(&file)
        .expect("metadata")
        .modified()
        .expect("time");

    scan_folder(&library, &music, &ScanOptions::default()).expect("scan");
    scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    let after = std::fs::read(&file).expect("read");
    let modified_after = std::fs::metadata(&file)
        .expect("metadata")
        .modified()
        .expect("time");
    assert_eq!(before, after, "the audio file must not be rewritten");
    assert_eq!(
        modified_before, modified_after,
        "the audio file must not be touched"
    );
}

#[test]
fn the_stored_content_hash_is_the_hash_of_the_file() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    let file = wav_file(&music, "track.wav", 440.0);

    scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks.len(), 1);
    let expected = phairdj_library::hash::sha256_file(&file).expect("hash");
    assert_eq!(tracks[0].content_hash.as_deref(), Some(expected.as_str()));
    assert_eq!(
        tracks[0].file_size_bytes,
        Some(std::fs::metadata(&file).expect("meta").len())
    );
}

#[test]
fn a_non_recursive_scan_stays_in_the_top_folder() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    wav_file(&music, "top.wav", 440.0);
    let sub = music.join("sub");
    std::fs::create_dir_all(&sub).expect("create sub");
    wav_file(&sub, "nested.wav", 880.0);

    let options = ScanOptions {
        recursive: false,
        ..Default::default()
    };
    let report = scan_folder(&library, &music, &options).expect("scan");

    assert_eq!(report.imported, 1);
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn a_recursive_scan_descends_into_sub_folders() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    wav_file(&music, "top.wav", 440.0);
    let sub = music.join("sub");
    std::fs::create_dir_all(&sub).expect("create sub");
    wav_file(&sub, "nested.wav", 880.0);

    let report = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    assert_eq!(report.imported, 2);
    assert_eq!(library.count().expect("count"), 2);
}

#[test]
fn the_ignore_patterns_exclude_files() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    wav_file(&music, "keep.wav", 440.0);
    wav_file(&music, "draft.wav", 880.0);

    let options = ScanOptions {
        ignore_globs: vec!["draft.*".to_string()],
        ..Default::default()
    };
    let report = scan_folder(&library, &music, &options).expect("scan");

    assert_eq!(report.imported, 1);
    assert_eq!(report.skipped, 1);
    let paths: Vec<String> = library
        .recent(10)
        .expect("recent")
        .into_iter()
        .map(|track| track.path)
        .collect();
    assert_eq!(paths.len(), 1);
    assert!(paths[0].ends_with("keep.wav"));
}

#[test]
fn a_symlink_is_skipped_by_default() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    let outside = dir.path().join("outside");
    std::fs::create_dir_all(&outside).expect("create folder");
    let target = wav_file(&outside, "source.wav", 440.0);
    std::os::unix::fs::symlink(&target, music.join("link.wav")).expect("symlink");

    let report = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    assert_eq!(report.imported, 0);
    assert_eq!(report.skipped, 1);
    assert_eq!(library.count().expect("count"), 0);
}

#[test]
fn a_symlink_is_imported_when_symlinks_are_followed() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    let outside = dir.path().join("outside");
    std::fs::create_dir_all(&outside).expect("create folder");
    let target = wav_file(&outside, "source.wav", 440.0);
    std::os::unix::fs::symlink(&target, music.join("link.wav")).expect("symlink");

    let options = ScanOptions {
        follow_symlinks: true,
        ..Default::default()
    };
    let report = scan_folder(&library, &music, &options).expect("scan");

    assert_eq!(report.imported, 1);
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn a_broken_symlink_is_reported_as_a_failure() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    std::os::unix::fs::symlink(music.join("missing.wav"), music.join("broken.wav"))
        .expect("symlink");

    let options = ScanOptions {
        follow_symlinks: true,
        ..Default::default()
    };
    let report = scan_folder(&library, &music, &options).expect("scan");

    assert_eq!(report.imported, 0);
    assert_eq!(report.failed.len(), 1);
    assert!(report.has_failures());
    assert!(report.errors()[0].contains("broken.wav"));
}

#[test]
fn a_moved_file_is_reassociated_instead_of_duplicated() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    let file = wav_file(&music, "track.wav", 440.0);

    scan_folder(&library, &music, &ScanOptions::default()).expect("scan");
    let moved = music.join("renamed.wav");
    std::fs::rename(&file, &moved).expect("rename");

    let report = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    assert_eq!(report.imported, 0);
    assert_eq!(report.duplicates, 1);
    assert_eq!(library.count().expect("count"), 1);
    let tracks = library.recent(10).expect("recent");
    assert!(tracks[0].path.ends_with("renamed.wav"));
}

#[test]
fn the_same_content_under_a_second_name_is_not_imported_twice() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    wav_file(&music, "original.wav", 440.0);
    std::fs::copy(music.join("original.wav"), music.join("copy.wav")).expect("copy");

    let report = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    assert_eq!(report.imported, 1);
    assert_eq!(report.duplicates, 1);
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn importing_one_file_twice_keeps_one_row() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    let file = wav_file(&music, "track.wav", 440.0);

    let first = import_file(&library, &file).expect("import");
    let second = import_file(&library, &file).expect("import");

    assert!(first.is_new());
    assert!(!second.is_new());
    assert_eq!(first.id(), second.id());
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn the_scan_report_counts_the_files_it_visited() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    wav_file(&music, "one.wav", 440.0);
    wav_file(&music, "two.wav", 880.0);
    std::fs::write(music.join("notes.txt"), b"not audio").expect("write");

    let report = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    assert_eq!(report.scanned_files, 3);
    assert_eq!(report.imported, 2);
    assert_eq!(report.skipped, 1);
}

#[test]
fn a_scan_of_an_empty_folder_imports_nothing() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");

    let report = scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    assert_eq!(report.imported, 0);
    assert_eq!(report.scanned_files, 0);
    assert_eq!(library.count().expect("count"), 0);
}

#[test]
fn the_scan_stores_the_path_relative_to_the_root() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    let artist = music.join("alpha");
    std::fs::create_dir_all(&artist).expect("create folder");
    wav_file(&artist, "track.wav", 440.0);

    scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks[0].rel_path.as_deref(), Some("alpha/track.wav"));
}

#[test]
fn the_scan_derives_the_title_from_the_file_name() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    let artist = music.join("alpha");
    std::fs::create_dir_all(&artist).expect("create folder");
    wav_file(&artist, "Strobe.wav", 440.0);

    scan_folder(&library, &music, &ScanOptions::default()).expect("scan");

    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks[0].title.as_deref(), Some("Strobe"));
    assert_eq!(tracks[0].artist.as_deref(), Some("alpha"));
}

#[test]
fn the_library_method_scans_a_folder() {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    wav_file(&music, "track.wav", 440.0);

    let report = library
        .scan_folder(&music, &ScanOptions::default())
        .expect("scan");

    assert_eq!(report.imported, 1);
    assert_eq!(library.count().expect("count"), 1);
}
