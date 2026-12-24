// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the CRUD helpers of the library.

mod common;

use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, Library, StemsState, Track};

fn library() -> (tempfile::TempDir, Library) {
    common::library()
}

#[test]
fn a_fresh_library_is_empty() {
    let (_dir, library) = library();
    assert_eq!(library.count().expect("count"), 0);
}

#[test]
fn a_track_survives_the_roundtrip_through_the_database() {
    let (_dir, library) = library();
    let mut track = Track::new_from_path("/music/song.flac");
    track.title = Some("Test Track".into());
    track.artist = Some("Test Artist".into());
    let id = library.insert_track(&track).expect("insert");

    let stored = library.get_track(id).expect("track");
    assert_eq!(stored.title.as_deref(), Some("Test Track"));
    assert_eq!(stored.artist.as_deref(), Some("Test Artist"));
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn the_content_hash_survives_the_roundtrip() {
    let (_dir, library) = library();
    let mut track = Track::new_from_path("/music/song.flac");
    track.content_hash = Some("abc123".into());
    track.file_size_bytes = Some(4096);
    track.file_mtime_ms = Some(1_700_000_000_000);
    let id = library.insert_track(&track).expect("insert");

    let stored = library.get_track(id).expect("track");
    assert_eq!(stored.content_hash.as_deref(), Some("abc123"));
    assert_eq!(stored.file_size_bytes, Some(4096));
    assert_eq!(stored.file_mtime_ms, Some(1_700_000_000_000));
}

#[test]
fn the_bpm_is_stored() {
    let (_dir, library) = library();
    let id = library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");
    library.set_bpm(id, 128.5).expect("set bpm");

    let stored = library.get_track(id).expect("track");
    assert!(stored.bpm.is_some());
    assert!((stored.bpm.expect("bpm") - 128.5).abs() < 0.01);
    assert!(stored.analyzed_at.is_some());
}

#[test]
fn the_key_survives_the_reopen_of_the_library() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let id = {
        let library = Library::open(&path).expect("open");
        let id = library
            .insert_track(&Track::new_from_path("/music/song.flac"))
            .expect("insert");
        library.set_key(id, "Am").expect("set key");
        id
    };

    // The key of a track belongs to the user: it must still be there when
    // the library is opened again.
    let library = Library::open(&path).expect("reopen");
    let stored = library.get_track(id).expect("track");
    assert_eq!(stored.key.as_deref(), Some("Am"));
    assert!(stored.analyzed_at.is_some());
}

#[test]
fn a_deleted_track_is_gone() {
    let (_dir, library) = library();
    let id = library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");
    library.delete(id).expect("delete");
    assert_eq!(library.count().expect("count"), 0);
}

#[test]
fn the_insert_returns_the_id_of_the_stored_track() {
    let (_dir, library) = library();
    let mut track = Track::new_from_path("/music/song.flac");
    let expected = track.id;
    let id = library.insert_track(&track).expect("insert");
    assert_eq!(id, expected);

    track.title = Some("Ignored".into());
    assert_eq!(library.get_track(id).expect("track").title, None);
}

#[test]
fn the_same_path_cannot_be_inserted_twice() {
    let (_dir, library) = library();
    library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");
    let error = library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect_err("the path column is unique");
    assert!(error.to_string().contains("database error"));
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn an_unknown_id_is_reported() {
    let (_dir, library) = library();
    let error = library.get_track(TrackId::new()).expect_err("unknown id");
    assert!(error.to_string().contains("track not found"));
}

#[test]
fn the_recent_tracks_are_sorted_by_the_import_time() {
    let (_dir, library) = library();
    for (index, name) in ["oldest.flac", "middle.flac", "newest.flac"]
        .iter()
        .enumerate()
    {
        let mut track = Track::new_from_path(format!("/music/{name}"));
        track.imported_at = 1_000 + index as i64;
        library.insert_track(&track).expect("insert");
    }

    let recent = library.recent(3).expect("recent");
    assert_eq!(recent.len(), 3);
    assert_eq!(recent[0].path, "/music/newest.flac");
    assert_eq!(recent[1].path, "/music/middle.flac");
    assert_eq!(recent[2].path, "/music/oldest.flac");
}

#[test]
fn the_recent_tracks_respect_the_limit() {
    let (_dir, library) = library();
    for index in 0..5 {
        let mut track = Track::new_from_path(format!("/music/{index}.flac"));
        track.imported_at = 1_000 + index;
        library.insert_track(&track).expect("insert");
    }
    assert_eq!(library.recent(2).expect("recent").len(), 2);
    assert_eq!(library.recent(0).expect("recent").len(), 0);
}

#[test]
fn deleting_an_unknown_track_keeps_the_count() {
    let (_dir, library) = library();
    library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");
    library.delete(TrackId::new()).expect("delete");
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn the_stems_state_is_stored() {
    let (_dir, library) = library();
    let id = library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");
    library
        .set_stems_state(id, StemsState::Cached)
        .expect("set");
    assert_eq!(
        library.get_track(id).expect("track").stems_state,
        StemsState::Cached
    );
    library
        .set_stems_state(id, StemsState::Failed)
        .expect("set");
    assert_eq!(
        library.get_track(id).expect("track").stems_state,
        StemsState::Failed
    );
}

#[test]
fn the_analysis_state_is_stored() {
    let (_dir, library) = library();
    let id = library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");
    library
        .set_analysis_state(id, AnalysisState::Analysing)
        .expect("set");
    assert_eq!(
        library.get_track(id).expect("track").analysis_state,
        AnalysisState::Analysing
    );
    library
        .set_analysis_state(id, AnalysisState::Done)
        .expect("set");
    assert_eq!(
        library.get_track(id).expect("track").analysis_state,
        AnalysisState::Done
    );
}

#[test]
fn a_failed_analysis_keeps_its_reason() {
    let (_dir, library) = library();
    let id = library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");
    library
        .set_analysis_state_with_reason(id, AnalysisState::Failed, Some("unsupported codec"))
        .expect("set");
    let stored = library.get_track(id).expect("track");
    assert_eq!(stored.analysis_state, AnalysisState::Failed);
    assert_eq!(stored.notes.as_deref(), Some("unsupported codec"));
}

#[test]
fn the_library_remembers_the_path_it_was_opened_from() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let library = Library::open(&path).expect("open");
    assert_eq!(library.path(), path.as_path());
}
