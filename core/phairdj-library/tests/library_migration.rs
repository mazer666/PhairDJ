// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the schema versioning and the migration chain
//! (AC-M1-07, LIB-004).

use phairdj_library::{Library, CURRENT_VERSION};

/// Create a database that looks like an old build: no version marker,
/// a `tracks` table with only a few columns and one row.
fn legacy_database(path: &std::path::Path) {
    let conn = rusqlite::Connection::open(path).expect("open");
    conn.execute_batch(
        "CREATE TABLE schema_version (version INTEGER NOT NULL);
         CREATE TABLE tracks (
            id            TEXT PRIMARY KEY,
            path          TEXT NOT NULL UNIQUE,
            title         TEXT,
            artist        TEXT,
            imported_at   INTEGER NOT NULL
         );
         INSERT INTO tracks (id, path, title, artist, imported_at)
            VALUES ('11111111-2222-3333-4444-555555555555', '/music/legacy.flac', 'Legacy', 'Old Artist', 42);
         PRAGMA user_version = 0;",
    )
    .expect("legacy schema");
}

/// A database at version 1, written by the previous build.
fn version_one_database(path: &std::path::Path) {
    let conn = rusqlite::Connection::open(path).expect("open");
    conn.execute_batch(phairdj_library::SCHEMA_V1)
        .expect("schema v1");
    conn.execute(
        "INSERT INTO tracks (id, path, imported_at, analysis_state, stems_state)
         VALUES ('66666666-7777-8888-9999-000000000000', '/music/v1.flac', 7, 'raw', 'pending')",
        [],
    )
    .expect("insert");
    conn.execute_batch(
        "INSERT INTO schema_version (version) VALUES (1);
         PRAGMA user_version = 1;",
    )
    .expect("version");
}

#[test]
fn a_database_without_a_version_is_migrated_to_the_current_version() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    legacy_database(&path);

    let library = Library::open(&path).expect("open");
    assert_eq!(library.count().expect("count"), 1);

    let conn = rusqlite::Connection::open(&path).expect("open");
    let table_version: i64 = conn
        .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
        .expect("schema version");
    assert_eq!(table_version, CURRENT_VERSION);
    let user_version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("user version");
    assert_eq!(user_version, CURRENT_VERSION);
}

#[test]
fn the_migration_keeps_the_existing_rows() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    legacy_database(&path);

    let library = Library::open(&path).expect("open");

    assert_eq!(library.count().expect("count"), 1);
    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks[0].path, "/music/legacy.flac");
    assert_eq!(tracks[0].title.as_deref(), Some("Legacy"));
}

#[test]
fn the_migration_adds_the_columns_the_legacy_table_is_missing() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    legacy_database(&path);

    Library::open(&path).expect("open");

    let conn = rusqlite::Connection::open(&path).expect("open");
    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(tracks)")
        .expect("prepare")
        .query_map([], |row| row.get::<_, String>(1))
        .expect("query")
        .collect::<rusqlite::Result<Vec<String>>>()
        .expect("rows");
    for expected in ["content_hash", "analysis_state", "stems_state", "notes"] {
        assert!(
            columns.iter().any(|column| column == expected),
            "column {expected} is missing: {columns:?}"
        );
    }
}

#[test]
fn a_database_at_version_one_is_migrated_to_the_current_version() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_one_database(&path);

    let library = Library::open(&path).expect("open");

    assert_eq!(library.count().expect("count"), 1);
    let user_version: i64 = rusqlite::Connection::open(&path)
        .expect("open")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("user version");
    assert_eq!(user_version, CURRENT_VERSION);
}

#[test]
fn the_migration_is_idempotent() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    legacy_database(&path);

    Library::open(&path).expect("open");
    Library::open(&path).expect("open again");
    let library = Library::open(&path).expect("open once more");

    let conn = rusqlite::Connection::open(&path).expect("open");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
        .expect("count");
    assert_eq!(rows, 1);
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn a_database_of_a_newer_build_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    {
        let library = Library::open(&path).expect("open");
        library
            .insert_track(&phairdj_library::Track::new_from_path("/music/song.flac"))
            .expect("insert");
        let conn = rusqlite::Connection::open(&path).expect("open");
        conn.execute_batch(&format!(
            "UPDATE schema_version SET version = {};
             PRAGMA user_version = {};",
            CURRENT_VERSION + 1,
            CURRENT_VERSION + 1
        ))
        .expect("bump version");
    }

    let error = match Library::open(&path) {
        Ok(_) => panic!("a newer database must be refused"),
        Err(error) => error,
    };
    let message = error.to_string();
    assert!(
        message.contains("newer than supported"),
        "unexpected error: {message}"
    );
    assert!(
        message.contains(&(CURRENT_VERSION + 1).to_string()),
        "the error must name the found version: {message}"
    );
}

#[test]
fn a_corrupted_database_is_reported_as_an_error() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    std::fs::write(&path, b"this is not a database").expect("write");

    let error = match Library::open(&path) {
        Ok(_) => panic!("a corrupted database must be refused"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("database error"));
}

#[test]
fn an_incompatible_schema_is_reported_as_an_error() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    {
        let conn = rusqlite::Connection::open(&path).expect("open");
        conn.execute_batch(
            "CREATE TABLE tracks (id TEXT PRIMARY KEY);
             CREATE TABLE schema_version (version INTEGER NOT NULL);
             INSERT INTO schema_version (version) VALUES (1);
             PRAGMA user_version = 1;",
        )
        .expect("incompatible schema");
    }

    let error = match Library::open(&path) {
        Ok(_) => panic!("an incompatible schema must be refused"),
        Err(error) => error,
    };
    let message = error.to_string();
    assert!(
        message.contains("missing the column(s) path"),
        "unexpected error: {message}"
    );
}

#[test]
fn an_interrupted_migration_leaves_the_database_at_the_old_version() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    legacy_database(&path);
    {
        // The trigger makes the version update fail, so the migration is
        // rolled back — the same situation as a killed process.
        let conn = rusqlite::Connection::open(&path).expect("open");
        conn.execute_batch(
            "CREATE TRIGGER block_version BEFORE INSERT ON schema_version
             BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
        )
        .expect("trigger");
    }

    assert!(
        Library::open(&path).is_err(),
        "the migration must fail while the trigger is in place"
    );

    // The old data is still there and the version was not advanced.
    let conn = rusqlite::Connection::open(&path).expect("open");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))
        .expect("count");
    assert_eq!(rows, 1);
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("user version");
    assert_eq!(version, 0);
}

#[test]
fn the_migration_succeeds_after_the_fault_is_removed() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    legacy_database(&path);
    {
        let conn = rusqlite::Connection::open(&path).expect("open");
        conn.execute_batch(
            "CREATE TRIGGER block_version BEFORE INSERT ON schema_version
             BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
        )
        .expect("trigger");
    }
    assert!(Library::open(&path).is_err());

    {
        let conn = rusqlite::Connection::open(&path).expect("open");
        conn.execute_batch("DROP TRIGGER block_version;")
            .expect("drop");
    }

    let library = Library::open(&path).expect("open after repair");
    assert_eq!(library.count().expect("count"), 1);
}

/// A database at version 5, written by the build before the manual
/// crates existed.
fn version_five_database(path: &std::path::Path) {
    let conn = rusqlite::Connection::open(path).expect("open");
    conn.execute_batch(phairdj_library::SCHEMA_V1)
        .expect("schema v1");
    phairdj_library::apply_v2(&conn).expect("schema v2");
    conn.execute_batch(phairdj_library::SCHEMA_V3)
        .expect("schema v3");
    phairdj_library::apply_v4(&conn).expect("schema v4");
    phairdj_library::apply_v5(&conn).expect("schema v5");
    conn.execute(
        "INSERT INTO tracks (id, path, imported_at, analysis_state, stems_state)
         VALUES ('77777777-8888-9999-aaaa-bbbbbbbbbbbb', '/music/v5.flac', 9, 'pending', 'pending')",
        [],
    )
    .expect("insert");
    conn.execute_batch(
        "INSERT INTO schema_version (version) VALUES (5);
         PRAGMA user_version = 5;",
    )
    .expect("version");
}

#[test]
fn a_database_at_version_five_is_migrated_to_the_current_version() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_five_database(&path);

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
fn the_migration_to_version_six_keeps_the_data_of_version_five() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_five_database(&path);

    let library = Library::open(&path).expect("open");

    // The tracks of the user are still there.
    assert_eq!(library.count().expect("count"), 1);
    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks[0].path, "/music/v5.flac");

    // The smart crates of the user are still there as well.
    let smart_crates = library.list_smart_crates().expect("the crates are listed");
    assert!(!smart_crates.is_empty(), "the smart crates must survive");

    // The new tables exist and are empty.
    assert!(library.list_crates().expect("listed").is_empty());
}

#[test]
fn the_migration_to_version_six_creates_the_tables_of_the_manual_crates() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_five_database(&path);

    Library::open(&path).expect("open");

    let conn = rusqlite::Connection::open(&path).expect("open");
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .expect("prepare")
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<rusqlite::Result<Vec<String>>>()
        .expect("rows");
    assert!(tables.contains(&"crates".to_string()), "{tables:?}");
    assert!(tables.contains(&"crate_tracks".to_string()), "{tables:?}");
}
