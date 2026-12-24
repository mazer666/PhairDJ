// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests of the loudness persistence (auto gain, part 1).
//!
//! The tests cover three things:
//!
//!  - a fresh library has the loudness columns and stores `NULL` for a
//!    track that was not measured,
//!  - a measured loudness survives the round trip through the database and
//!    the reopen of the library,
//!  - a library of an older build (without the loudness columns) is
//!    migrated without losing a single row.

use phairdj_library::{Library, Track, CURRENT_VERSION};

/// Open a library in a temporary directory.
fn library() -> (tempfile::TempDir, Library) {
    let dir = tempfile::tempdir().expect("tmpdir");
    let library = Library::open(dir.path().join("library.db")).expect("open");
    (dir, library)
}

/// A database of the previous build: the schema of version 3, without the
/// loudness columns, holding one track.
fn version_three_database(path: &std::path::Path) {
    let conn = rusqlite::Connection::open(path).expect("open");
    phairdj_library::apply_v1(&conn).expect("schema v1");
    phairdj_library::apply_v2(&conn).expect("schema v2");
    conn.execute_batch(phairdj_library::SCHEMA_V3)
        .expect("schema v3");
    conn.execute(
        "INSERT INTO tracks (id, path, imported_at, analysis_state, stems_state)
         VALUES ('77777777-8888-9999-0000-111111111111', '/music/old.flac', 9, 'done', 'pending')",
        [],
    )
    .expect("insert");
    conn.execute_batch(
        "INSERT INTO schema_version (version) VALUES (3);
         PRAGMA user_version = 3;",
    )
    .expect("version");
}

#[test]
fn a_fresh_library_has_the_loudness_columns() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    Library::open(&path).expect("open");

    let conn = rusqlite::Connection::open(&path).expect("open");
    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(tracks)")
        .expect("prepare")
        .query_map([], |row| row.get::<_, String>(1))
        .expect("query")
        .collect::<rusqlite::Result<Vec<String>>>()
        .expect("rows");
    for expected in ["loudness_lufs", "peak_dbfs", "true_peak_dbfs"] {
        assert!(
            columns.iter().any(|column| column == expected),
            "column {expected} is missing: {columns:?}"
        );
    }
}

#[test]
fn an_unmeasured_track_has_no_loudness() {
    let (_dir, library) = library();
    let id = library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");

    let stored = library.get_track(id).expect("track");
    assert!(stored.loudness_lufs.is_none());
    assert!(stored.peak_dbfs.is_none());
    assert!(stored.true_peak_dbfs.is_none());
}

#[test]
fn the_loudness_survives_the_round_trip() {
    let (_dir, library) = library();
    let id = library
        .insert_track(&Track::new_from_path("/music/song.flac"))
        .expect("insert");

    library
        .set_loudness(id, -12.5, -3.25)
        .expect("set loudness");

    let stored = library.get_track(id).expect("track");
    let lufs = stored.loudness_lufs.expect("a loudness");
    let peak = stored.peak_dbfs.expect("a peak");
    assert!(
        (lufs - (-12.5)).abs() < 0.001,
        "unexpected loudness: {lufs}"
    );
    assert!((peak - (-3.25)).abs() < 0.001, "unexpected peak: {peak}");
    assert!(stored.analyzed_at.is_some());
}

#[test]
fn the_loudness_survives_the_reopen_of_the_library() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let id = {
        let library = Library::open(&path).expect("open");
        let id = library
            .insert_track(&Track::new_from_path("/music/song.flac"))
            .expect("insert");
        library
            .set_loudness_measurement(id, -12.5, -3.25, -2.75)
            .expect("set loudness");
        id
    };

    let library = Library::open(&path).expect("reopen");
    let stored = library.get_track(id).expect("track");
    let lufs = stored.loudness_lufs.expect("a loudness");
    let peak = stored.peak_dbfs.expect("a peak");
    let true_peak = stored.true_peak_dbfs.expect("a true peak");
    assert!(
        (lufs - (-12.5)).abs() < 0.001,
        "unexpected loudness: {lufs}"
    );
    assert!((peak - (-3.25)).abs() < 0.001, "unexpected peak: {peak}");
    assert!(
        (true_peak - (-2.75)).abs() < 0.001,
        "unexpected true peak: {true_peak}"
    );
}

#[test]
fn a_library_of_the_previous_build_is_migrated() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_three_database(&path);

    let library = Library::open(&path).expect("open");

    // The row of the old library is still there ...
    assert_eq!(library.count().expect("count"), 1);
    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks[0].path, "/music/old.flac");
    // ... and it has no loudness yet, because it was never measured.
    assert!(tracks[0].loudness_lufs.is_none());
    assert!(tracks[0].peak_dbfs.is_none());

    let user_version: i64 = rusqlite::Connection::open(&path)
        .expect("open")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("user version");
    assert_eq!(user_version, CURRENT_VERSION);
}

#[test]
fn the_migration_of_the_loudness_columns_is_idempotent() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_three_database(&path);

    Library::open(&path).expect("open");
    Library::open(&path).expect("open again");

    let conn = rusqlite::Connection::open(&path).expect("open");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
        .expect("count");
    assert_eq!(rows, 1);
    let library = Library::open(&path).expect("open once more");
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn a_migrated_track_can_be_measured_afterwards() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_three_database(&path);

    let library = Library::open(&path).expect("open");
    let id = library.recent(10).expect("recent")[0].id;
    library.set_loudness(id, -9.0, -2.0).expect("set loudness");

    let stored = library.get_track(id).expect("track");
    let lufs = stored.loudness_lufs.expect("a loudness");
    assert!((lufs - (-9.0)).abs() < 0.001, "unexpected loudness: {lufs}");
}
