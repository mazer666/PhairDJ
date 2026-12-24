// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the beatgrid persistence, the manual override and
//! the invalidation of a stale cache.
//!
//! Acceptance criteria: AC-M4-02 (the beatgrid is persisted, versioned with
//! the schema and read back unchanged after a restart), AC-M4-03 (a manual
//! beatgrid override is possible and survives a restart), AC-M4-08 (the
//! analysis cache is invalidated when the source file changes).
//! Requirements: BPM-002, BPM-003, LIB-009.

use phairdj_core::TrackId;
use phairdj_library::{
    apply_v1, apply_v2, AnalysisState, BeatgridRecord, Library, Track, CURRENT_VERSION,
};

/// A track with a content hash, as the importer stores it.
fn track_with_hash(path: &str, content_hash: &str) -> Track {
    let mut track = Track::new_from_path(path);
    track.content_hash = Some(content_hash.to_string());
    track
}

/// Build a database of the previous build (schema version 2).
///
/// The schema statements of the earlier versions are applied by the crate
/// itself, so the fixture cannot drift away from the real migration path.
fn version_two_database(path: &std::path::Path) {
    let conn = rusqlite::Connection::open(path).expect("open");
    apply_v1(&conn).expect("schema v1");
    apply_v2(&conn).expect("schema v2");
    conn.execute(
        "INSERT INTO tracks (id, path, imported_at, analysis_state, stems_state, content_hash)
         VALUES ('22222222-3333-4444-5555-666666666666', '/music/v2.flac', 11, 'pending', 'pending', 'hash-v2')",
        [],
    )
    .expect("insert");
    conn.execute_batch(
        "INSERT INTO schema_version (version) VALUES (2);
         PRAGMA user_version = 2;",
    )
    .expect("version");
}

/// The names of the tables of a database file.
fn tables(path: &std::path::Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(path).expect("open");
    let mut statement = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .expect("prepare");
    let names = statement
        .query_map([], |row| row.get::<_, String>(0))
        .expect("query")
        .collect::<rusqlite::Result<Vec<String>>>()
        .expect("rows");
    names
}

// ---------------------------------------------------------------------------
// Migration to version 3
// ---------------------------------------------------------------------------

#[test]
fn a_database_at_version_two_is_migrated_to_the_current_version() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_two_database(&path);

    let library = Library::open(&path).expect("open");

    assert_eq!(library.count().expect("count"), 1);
    let user_version: i64 = rusqlite::Connection::open(&path)
        .expect("open")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("user version");
    assert_eq!(user_version, CURRENT_VERSION);
    assert_eq!(CURRENT_VERSION, 10);
}

#[test]
fn the_migration_to_version_three_keeps_the_tracks_and_their_hash() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_two_database(&path);

    let library = Library::open(&path).expect("open");

    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].path, "/music/v2.flac");
    assert_eq!(tracks[0].content_hash.as_deref(), Some("hash-v2"));
}

#[test]
fn the_migration_to_version_three_creates_the_beatgrid_table() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_two_database(&path);
    assert!(
        !tables(&path).contains(&"beatgrids".to_string()),
        "the fixture must not contain the table yet"
    );

    Library::open(&path).expect("open");

    assert!(tables(&path).contains(&"beatgrids".to_string()));
}

#[test]
fn a_migrated_database_accepts_a_beatgrid() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_two_database(&path);

    let library = Library::open(&path).expect("open");
    let track_id = TrackId::parse("22222222-3333-4444-5555-666666666666").expect("track id");
    library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 128.0, 1024, 44_100, "hash-v2",
        ))
        .expect("set beatgrid");

    let stored = library.get_beatgrid(track_id).expect("get").expect("some");
    assert_eq!(stored.bpm, 128.0);
}

// ---------------------------------------------------------------------------
// Persistence (AC-M4-02)
// ---------------------------------------------------------------------------

#[test]
fn a_beatgrid_is_read_back_unchanged_after_a_restart() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let track_id;
    {
        let library = Library::open(&path).expect("open");
        track_id = library
            .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
            .expect("insert");
        let mut record = BeatgridRecord::detected(track_id, 128.5, 4096, 44_100, "hash-a");
        record.reliable = true;
        record.updated_at = 1_700_000_000_000;
        library.set_beatgrid(&record).expect("set beatgrid");
    }

    // The library is opened again — a restart of the application.
    let library = Library::open(&path).expect("reopen");
    let stored = library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .expect("a beatgrid is stored");

    assert_eq!(stored.track_id, track_id);
    assert_eq!(stored.bpm, 128.5);
    assert_eq!(stored.first_beat_frame, 4096);
    assert_eq!(stored.sample_rate, 44_100);
    assert!(stored.reliable);
    assert!(!stored.manual_override);
    assert_eq!(stored.content_hash, "hash-a");
    assert_eq!(stored.updated_at, 1_700_000_000_000);
}

#[test]
fn storing_a_beatgrid_updates_the_tempo_and_the_analysis_state() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");

    library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 140.0, 0, 48_000, "hash-a",
        ))
        .expect("set beatgrid");

    let track = library.get_track(track_id).expect("track");
    assert_eq!(track.bpm, Some(140.0));
    assert_eq!(track.analysis_state, AnalysisState::Done);
}

#[test]
fn a_second_beatgrid_replaces_the_first_one() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");

    library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 128.0, 0, 44_100, "hash-a",
        ))
        .expect("set beatgrid");
    library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 132.0, 512, 44_100, "hash-a",
        ))
        .expect("set beatgrid again");

    let stored = library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .expect("a beatgrid is stored");
    assert_eq!(stored.bpm, 132.0);
    assert_eq!(stored.first_beat_frame, 512);
}

#[test]
fn a_track_without_a_beatgrid_has_none() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");

    assert!(library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .is_none());
}

#[test]
fn a_beatgrid_of_an_unknown_track_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");

    let error = library
        .set_beatgrid(&BeatgridRecord::detected(
            TrackId::new(),
            128.0,
            0,
            44_100,
            "hash-a",
        ))
        .expect_err("the track does not exist");
    assert!(
        error.to_string().to_lowercase().contains("foreign key"),
        "unexpected error: {error}"
    );
}

#[test]
fn an_impossible_tempo_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");

    let error = library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 0.0, 0, 44_100, "hash-a",
        ))
        .expect_err("a tempo of zero is impossible");
    assert!(
        error.to_string().contains("invalid beatgrid"),
        "unexpected error: {error}"
    );
    assert!(library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .is_none());
}

// ---------------------------------------------------------------------------
// Manual override (AC-M4-03)
// ---------------------------------------------------------------------------

#[test]
fn a_manual_override_survives_a_restart() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let track_id;
    {
        let library = Library::open(&path).expect("open");
        track_id = library
            .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
            .expect("insert");
        library
            .set_beatgrid(&BeatgridRecord::detected(
                track_id, 128.0, 0, 44_100, "hash-a",
            ))
            .expect("set beatgrid");
        library
            .set_manual_beatgrid_override(track_id, 126.5, 2048, 44_100)
            .expect("override");
    }

    let library = Library::open(&path).expect("reopen");
    let stored = library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .expect("a beatgrid is stored");

    assert!(stored.manual_override);
    assert_eq!(stored.bpm, 126.5);
    assert_eq!(stored.first_beat_frame, 2048);
    assert_eq!(stored.sample_rate, 44_100);
    // The override replaces the detected grid; it is not a second grid.
    assert_eq!(stored.content_hash, "hash-a");
}

#[test]
fn a_manual_override_updates_the_tempo_of_the_track() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");

    library
        .set_manual_beatgrid_override(track_id, 126.5, 2048, 44_100)
        .expect("override");

    let track = library.get_track(track_id).expect("track");
    assert_eq!(track.bpm, Some(126.5));
    assert_eq!(track.analysis_state, AnalysisState::Done);
}

#[test]
fn a_manual_override_of_an_unknown_track_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");

    let error = library
        .set_manual_beatgrid_override(TrackId::new(), 126.5, 2048, 44_100)
        .expect_err("the track does not exist");
    assert!(
        error.to_string().contains("track not found"),
        "unexpected error: {error}"
    );
}

#[test]
fn a_manual_override_with_an_impossible_tempo_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");

    let error = library
        .set_manual_beatgrid_override(track_id, -1.0, 2048, 44_100)
        .expect_err("a negative tempo is impossible");
    assert!(
        error.to_string().contains("invalid beatgrid"),
        "unexpected error: {error}"
    );
}

// ---------------------------------------------------------------------------
// Cache invalidation (AC-M4-08)
// ---------------------------------------------------------------------------

#[test]
fn a_changed_content_hash_invalidates_the_cached_beatgrid() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");
    library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 128.0, 0, 44_100, "hash-a",
        ))
        .expect("set beatgrid");

    // The file was replaced: the content hash changed.
    let invalidated = library
        .invalidate_stale_beatgrid(track_id, "hash-b")
        .expect("invalidate");

    assert!(invalidated);
    assert!(library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .is_none());
}

#[test]
fn an_invalidated_beatgrid_puts_the_track_back_into_the_pending_state() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");
    library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 128.0, 0, 44_100, "hash-a",
        ))
        .expect("set beatgrid");
    assert_eq!(
        library.get_track(track_id).expect("track").analysis_state,
        AnalysisState::Done
    );

    library
        .invalidate_stale_beatgrid(track_id, "hash-b")
        .expect("invalidate");

    let track = library.get_track(track_id).expect("track");
    assert_eq!(track.analysis_state, AnalysisState::Pending);
}

#[test]
fn an_unchanged_content_hash_keeps_the_cached_beatgrid() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");
    library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 128.0, 0, 44_100, "hash-a",
        ))
        .expect("set beatgrid");

    let invalidated = library
        .invalidate_stale_beatgrid(track_id, "hash-a")
        .expect("invalidate");

    assert!(!invalidated);
    let stored = library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .expect("the beatgrid is still there");
    assert_eq!(stored.bpm, 128.0);
}

#[test]
fn a_track_without_a_beatgrid_is_not_invalidated() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");

    let invalidated = library
        .invalidate_stale_beatgrid(track_id, "hash-b")
        .expect("invalidate");

    assert!(!invalidated);
}

#[test]
fn a_manual_override_is_invalidated_when_the_file_changes() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");
    library
        .set_manual_beatgrid_override(track_id, 126.5, 2048, 44_100)
        .expect("override");

    let invalidated = library
        .invalidate_stale_beatgrid(track_id, "hash-b")
        .expect("invalidate");

    assert!(invalidated);
    assert!(library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .is_none());
}

#[test]
fn an_invalidated_beatgrid_stays_invalid_after_a_restart() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let track_id;
    {
        let library = Library::open(&path).expect("open");
        track_id = library
            .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
            .expect("insert");
        library
            .set_beatgrid(&BeatgridRecord::detected(
                track_id, 128.0, 0, 44_100, "hash-a",
            ))
            .expect("set beatgrid");
        library
            .invalidate_stale_beatgrid(track_id, "hash-b")
            .expect("invalidate");
    }

    let library = Library::open(&path).expect("reopen");
    assert!(library
        .get_beatgrid(track_id)
        .expect("get beatgrid")
        .is_none());
    assert_eq!(
        library.get_track(track_id).expect("track").analysis_state,
        AnalysisState::Pending
    );
}

#[test]
fn deleting_a_track_removes_its_beatgrid() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let library = Library::open(&path).expect("open");
    let track_id = library
        .insert_track(&track_with_hash("/music/song.flac", "hash-a"))
        .expect("insert");
    library
        .set_beatgrid(&BeatgridRecord::detected(
            track_id, 128.0, 0, 44_100, "hash-a",
        ))
        .expect("set beatgrid");

    library.delete(track_id).expect("delete");

    let rows: i64 = rusqlite::Connection::open(&path)
        .expect("open")
        .query_row("SELECT COUNT(*) FROM beatgrids", [], |row| row.get(0))
        .expect("count");
    assert_eq!(rows, 0);
}
