// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the persistence of the phrases and sections of a
//! track (BPM-004).
//!
//! Acceptance criterion BPM-004.2: every detected section is stored with a
//! start time, an end time, a kind and a confidence value in the database.
//!
//! The tests cover the migration to version 7, the round trip of the
//! phrases, the replacement of the phrases of a track and the removal of
//! the phrases together with their track.

use std::path::Path;

use phairdj_core::TrackId;
use phairdj_library::{Library, SectionKind, StoredPhrase, CURRENT_VERSION};

/// The identifier of the track of the tests.
const TRACK_ID: &str = "88888888-9999-aaaa-bbbb-cccccccccccc";

/// A database at version 6, written by the build before the phrases
/// existed.
///
/// The schema statements of the earlier versions are applied by the crate
/// itself, so the fixture cannot drift away from the real migration path.
fn version_six_database(path: &Path) {
    let conn = rusqlite::Connection::open(path).expect("open");
    phairdj_library::apply_v1(&conn).expect("schema v1");
    phairdj_library::apply_v2(&conn).expect("schema v2");
    phairdj_library::apply_v3(&conn).expect("schema v3");
    phairdj_library::apply_v4(&conn).expect("schema v4");
    phairdj_library::apply_v5(&conn).expect("schema v5");
    phairdj_library::apply_v6(&conn).expect("schema v6");

    conn.execute(
        "INSERT INTO tracks (
            id, path, imported_at, analysis_state, stems_state, content_hash,
            loudness_lufs, peak_dbfs, true_peak_dbfs
         ) VALUES (
            '88888888-9999-aaaa-bbbb-cccccccccccc', '/music/v6.flac', 5,
            'done', 'pending', 'hash-v6', -8.5, -1.2, -0.9
         )",
        [],
    )
    .expect("track");

    conn.execute(
        "INSERT INTO beatgrids (
            track_id, bpm, first_beat_frame, sample_rate,
            reliable, manual_override, content_hash, updated_at
         ) VALUES (
            '88888888-9999-aaaa-bbbb-cccccccccccc', 128.0, 1024, 44100,
            1, 0, 'hash-v6', 99
         )",
        [],
    )
    .expect("beatgrid");

    conn.execute(
        "INSERT INTO crates (name, created_at) VALUES ('Favourites', 1)",
        [],
    )
    .expect("crate");

    conn.execute(
        "INSERT INTO crate_tracks (crate_id, track_id, position, added_at)
         VALUES (1, '88888888-9999-aaaa-bbbb-cccccccccccc', 0, 1)",
        [],
    )
    .expect("membership");

    conn.execute_batch(
        "INSERT INTO schema_version (version) VALUES (6);
         PRAGMA user_version = 6;",
    )
    .expect("version");
}

/// The phrases of the track of the tests.
///
/// The list holds the classic form of a dance track: a quiet intro, a
/// loud drop, a quiet break, a second drop and a quiet outro.
fn phrases_of(track_id: TrackId) -> Vec<StoredPhrase> {
    let kinds = [
        SectionKind::Intro,
        SectionKind::Drop,
        SectionKind::Break,
        SectionKind::Drop,
        SectionKind::Outro,
    ];
    let labels = ["Intro", "Drop 1", "Break", "Drop 2", "Outro"];

    kinds
        .iter()
        .zip(labels.iter())
        .enumerate()
        .map(|(index, (kind, label))| StoredPhrase {
            track_id,
            position_index: index as u32,
            kind: *kind,
            label: (*label).to_string(),
            start_seconds: index as f32 * 16.0,
            end_seconds: (index + 1) as f32 * 16.0,
            start_frame: index as u64 * 705_600,
            confidence: 0.6 + index as f32 * 0.05,
        })
        .collect()
}

/// The track of the tests, in a fresh library.
fn library_with_track(directory: &Path) -> (Library, TrackId) {
    let library = Library::open(directory.join("library.db")).expect("the library opens");
    let track_id = library
        .insert_track(&phairdj_library::Track::new_from_path("/music/song.flac"))
        .expect("the track is stored");
    (library, track_id)
}

// ---------------------------------------------------------------------------
// The migration to version 7
// ---------------------------------------------------------------------------

#[test]
fn a_database_at_version_six_is_migrated_to_the_current_version() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_six_database(&path);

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
fn the_migration_to_version_seven_keeps_the_data_of_version_six() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_six_database(&path);

    let library = Library::open(&path).expect("open");

    // The track of the user is still there, with its analysis.
    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].path, "/music/v6.flac");
    assert_eq!(tracks[0].loudness_lufs, Some(-8.5));
    assert_eq!(tracks[0].peak_dbfs, Some(-1.2));
    assert_eq!(tracks[0].true_peak_dbfs, Some(-0.9));

    // The beatgrid of the user is still there.
    let track_id = TrackId::parse(TRACK_ID).expect("the id of the track");
    let grid = library.get_beatgrid(track_id).expect("the grid is read");
    let grid = grid.expect("the grid is there");
    assert_eq!(grid.bpm, 128.0);
    assert_eq!(grid.first_beat_frame, 1024);

    // The crates of the user are still there, with their membership.
    let crates = library.list_crates().expect("the crates are listed");
    assert_eq!(crates.len(), 1);
    assert_eq!(crates[0].name, "Favourites");
    let members = library
        .list_crate_track_ids(crates[0].id)
        .expect("the members are listed");
    assert_eq!(members, vec![track_id]);
}

#[test]
fn the_migration_to_version_seven_creates_the_table_of_the_phrases() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_six_database(&path);

    let library = Library::open(&path).expect("open");

    let conn = rusqlite::Connection::open(&path).expect("open");
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .expect("prepare")
        .query_map([], |row| row.get::<_, String>(0))
        .expect("query")
        .collect::<rusqlite::Result<Vec<String>>>()
        .expect("rows");
    assert!(tables.contains(&"track_phrases".to_string()), "{tables:?}");

    // The new table starts empty: the phrases of the user are measured
    // again, they are not invented.
    let track_id = TrackId::parse(TRACK_ID).expect("the id of the track");
    assert!(library
        .phrases_for_track(track_id)
        .expect("the phrases are read")
        .is_empty());
}

#[test]
fn the_migration_to_version_seven_is_idempotent() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_six_database(&path);

    Library::open(&path).expect("open");
    Library::open(&path).expect("open again");
    let library = Library::open(&path).expect("open once more");

    assert_eq!(library.count().expect("count"), 1);
    let rows: i64 = rusqlite::Connection::open(&path)
        .expect("open")
        .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
        .expect("count");
    assert_eq!(rows, 1);
}

// ---------------------------------------------------------------------------
// The phrases of a track
// ---------------------------------------------------------------------------

#[test]
fn the_phrases_of_a_track_are_read_back_unchanged() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track_id) = library_with_track(dir.path());

    let phrases = phrases_of(track_id);
    library
        .set_phrases(track_id, &phrases)
        .expect("the phrases are stored");

    let stored = library
        .phrases_for_track(track_id)
        .expect("the phrases are read");

    assert_eq!(stored.len(), phrases.len());
    for (stored, phrase) in stored.iter().zip(phrases.iter()) {
        assert_eq!(stored.track_id, phrase.track_id);
        assert_eq!(stored.position_index, phrase.position_index);
        assert_eq!(stored.kind, phrase.kind);
        assert_eq!(stored.label, phrase.label);
        assert_eq!(stored.start_seconds, phrase.start_seconds);
        assert_eq!(stored.end_seconds, phrase.end_seconds);
        assert_eq!(stored.start_frame, phrase.start_frame);
        assert_eq!(stored.confidence, phrase.confidence);
    }
}

#[test]
fn the_phrases_of_a_track_survive_a_restart() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let track_id = {
        let library = Library::open(&path).expect("the library opens");
        let track_id = library
            .insert_track(&phairdj_library::Track::new_from_path("/music/song.flac"))
            .expect("the track is stored");
        library
            .set_phrases(track_id, &phrases_of(track_id))
            .expect("the phrases are stored");
        track_id
    };

    // The library is closed and opened again, as the application does.
    let library = Library::open(&path).expect("the library opens again");
    let stored = library
        .phrases_for_track(track_id)
        .expect("the phrases are read");

    assert_eq!(stored.len(), 5);
    assert_eq!(stored[0].kind, SectionKind::Intro);
    assert_eq!(stored[1].label, "Drop 1");
    assert_eq!(stored[3].label, "Drop 2");
}

#[test]
fn storing_the_phrases_of_a_track_again_replaces_the_old_ones() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track_id) = library_with_track(dir.path());

    library
        .set_phrases(track_id, &phrases_of(track_id))
        .expect("the phrases are stored");

    // A second measurement of the same track replaces the first one.
    let mut shorter = phrases_of(track_id);
    shorter.truncate(2);
    library
        .set_phrases(track_id, &shorter)
        .expect("the phrases are stored again");

    let stored = library
        .phrases_for_track(track_id)
        .expect("the phrases are read");

    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].kind, SectionKind::Intro);
    assert_eq!(stored[1].kind, SectionKind::Drop);
}

#[test]
fn storing_no_phrase_removes_the_phrases_of_the_track() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track_id) = library_with_track(dir.path());

    library
        .set_phrases(track_id, &phrases_of(track_id))
        .expect("the phrases are stored");
    library
        .set_phrases(track_id, &[])
        .expect("the phrases are removed");

    assert!(library
        .phrases_for_track(track_id)
        .expect("the phrases are read")
        .is_empty());
}

#[test]
fn the_phrases_of_a_track_keep_their_order() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track_id) = library_with_track(dir.path());

    // The phrases are written in the wrong order on purpose: the
    // position of a phrase is what decides the order of the track.
    let mut phrases = phrases_of(track_id);
    phrases.reverse();
    library
        .set_phrases(track_id, &phrases)
        .expect("the phrases are stored");

    let stored = library
        .phrases_for_track(track_id)
        .expect("the phrases are read");

    let kinds: Vec<SectionKind> = stored.iter().map(|phrase| phrase.kind).collect();
    assert_eq!(
        kinds,
        vec![
            SectionKind::Intro,
            SectionKind::Drop,
            SectionKind::Break,
            SectionKind::Drop,
            SectionKind::Outro,
        ]
    );
}

#[test]
fn the_phrases_of_a_track_are_removed_with_the_track() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track_id) = library_with_track(dir.path());

    library
        .set_phrases(track_id, &phrases_of(track_id))
        .expect("the phrases are stored");
    assert_eq!(
        library
            .phrases_for_track(track_id)
            .expect("the phrases are read")
            .len(),
        5
    );

    library.delete(track_id).expect("the track is deleted");

    // The cascade of the database removed the phrases with the track:
    // no dangling phrase is left behind.
    assert!(library
        .phrases_for_track(track_id)
        .expect("the phrases are read")
        .is_empty());
}

#[test]
fn the_phrases_of_a_track_that_is_not_in_the_library_are_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, _track_id) = library_with_track(dir.path());

    let unknown = TrackId::new();
    let result = library.set_phrases(unknown, &phrases_of(unknown));

    assert!(
        result.is_err(),
        "the phrases of a track that is not in the library must be refused"
    );
}

#[test]
fn the_phrases_of_one_track_do_not_leak_into_another() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track_id) = library_with_track(dir.path());
    let other_id = library
        .insert_track(&phairdj_library::Track::new_from_path("/music/other.flac"))
        .expect("the track is stored");

    library
        .set_phrases(track_id, &phrases_of(track_id))
        .expect("the phrases are stored");

    assert!(library
        .phrases_for_track(other_id)
        .expect("the phrases are read")
        .is_empty());
}
