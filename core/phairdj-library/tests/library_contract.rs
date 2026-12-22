// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The public contract of `phairdj-library`.
//!
//! The desktop shell codes against exactly these signatures.  The test
//! pins them down: if a name or a type changes, this file stops to
//! compile and the team notices immediately.

mod common;

use std::path::{Path, PathBuf};

use common::wav_file;
use phairdj_core::TrackId;
use phairdj_library::{
    AnalysisState, IntegrityReport, Library, Query, ScanOptions, ScanReport, Track,
};

#[test]
fn the_documented_signatures_are_available() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    // Library::open(path) -> Result<Library>
    let library: Library = Library::open(&path).expect("open");

    // Library::count() -> Result<i64>
    let count: i64 = library.count().expect("count");
    assert_eq!(count, 0);

    // Library::recent(limit: u32) -> Result<Vec<Track>>
    let recent: Vec<Track> = library.recent(10).expect("recent");
    assert!(recent.is_empty());

    // Library::search(query: &Query) -> Result<Vec<Track>>
    let found: Vec<Track> = library.search(&Query::default()).expect("search");
    assert!(found.is_empty());

    // Library::scan_folder(root: &Path, options: &ScanOptions) -> Result<ScanReport>
    let music = dir.path().join("music");
    let artist = music.join("alpha");
    std::fs::create_dir_all(&artist).expect("create folder");
    wav_file(&artist, "Strobe.wav", 440.0);
    let report: ScanReport = library
        .scan_folder(&music, &ScanOptions::default())
        .expect("scan");
    assert_eq!(report.imported, 1);

    // Library::set_analysis_state(id: TrackId, state: AnalysisState) -> Result<()>
    let id: TrackId = library.recent(1).expect("recent")[0].id;
    library
        .set_analysis_state(id, AnalysisState::Analysing)
        .expect("set state");
    library
        .set_analysis_state(id, AnalysisState::Done)
        .expect("set state");

    // Library::backup(destination: &Path) -> Result<PathBuf>
    let destination: PathBuf = dir.path().join("backup.db");
    let written: PathBuf = library.backup(&destination).expect("backup");
    assert_eq!(written, destination);

    // Library::integrity_check() -> Result<IntegrityReport>
    let integrity: IntegrityReport = library.integrity_check().expect("integrity");
    assert!(integrity.ok);
}

#[test]
fn the_analysis_state_survives_a_restart() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let id = {
        let library = Library::open(&path).expect("open");
        let id = library
            .insert_track(&Track::new_from_path("/music/song.flac"))
            .expect("insert");
        library
            .set_analysis_state(id, AnalysisState::Analysing)
            .expect("set state");
        id
    };

    // Re-open the database: the state must still be there.
    let library = Library::open(&path).expect("reopen");
    let track = library.get_track(id).expect("track");
    assert_eq!(track.analysis_state, AnalysisState::Analysing);

    library
        .set_analysis_state(id, AnalysisState::Done)
        .expect("set state");
    drop(library);

    let library = Library::open(&path).expect("reopen");
    let track = library.get_track(id).expect("track");
    assert_eq!(track.analysis_state, AnalysisState::Done);
    assert!(track.analyzed_at.is_some());
}

#[test]
fn a_failed_analysis_keeps_its_reason_after_a_restart() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let id = {
        let library = Library::open(&path).expect("open");
        let id = library
            .insert_track(&Track::new_from_path("/music/song.flac"))
            .expect("insert");
        library
            .set_analysis_state_with_reason(id, AnalysisState::Failed, Some("broken file"))
            .expect("set state");
        id
    };

    let library = Library::open(&path).expect("reopen");
    let track = library.get_track(id).expect("track");
    assert_eq!(track.analysis_state, AnalysisState::Failed);
    assert_eq!(track.notes.as_deref(), Some("broken file"));
}

#[test]
fn a_scanned_library_survives_a_restart() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let music = dir.path().join("music");
    let artist = music.join("alpha");
    std::fs::create_dir_all(&artist).expect("create folder");
    wav_file(&artist, "Strobe.wav", 440.0);

    {
        let library = Library::open(&path).expect("open");
        library
            .scan_folder(&music, &ScanOptions::default())
            .expect("scan");
    }

    let library = Library::open(&path).expect("reopen");
    assert_eq!(library.count().expect("count"), 1);
    let query = Query {
        text: Some("strobe".into()),
        ..Default::default()
    };
    let found = library.search(&query).expect("search");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].artist.as_deref(), Some("alpha"));
    assert!(found[0].content_hash.is_some());
}

#[test]
fn the_analysis_state_of_a_scanned_track_starts_at_pending() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("create folder");
    wav_file(&music, "track.wav", 440.0);

    let library = Library::open(&path).expect("open");
    library
        .scan_folder(&music, &ScanOptions::default())
        .expect("scan");

    let track = library.recent(1).expect("recent").remove(0);
    assert_eq!(track.analysis_state, AnalysisState::Pending);
}

#[test]
fn the_scan_options_carry_the_settings_of_the_library() {
    let options = ScanOptions {
        recursive: true,
        follow_symlinks: false,
        ignore_globs: vec!["*.tmp".to_string()],
    };
    assert!(options.recursive);
    assert!(!options.follow_symlinks);
    assert_eq!(options.ignore_globs, vec!["*.tmp".to_string()]);

    let default = ScanOptions::default();
    assert!(default.recursive);
    assert!(!default.follow_symlinks);
    assert!(default.ignore_globs.is_empty());
}

#[test]
fn the_library_path_is_the_file_it_was_opened_from() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let library = Library::open(&path).expect("open");
    assert_eq!(library.path(), Path::new(&path));
}
