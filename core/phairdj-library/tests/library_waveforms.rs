// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the cached waveform of a track (schema version 8).
//!
//! The tests cover the migration from version 7, the round trip of the
//! peaks, the invalidation of the cache by the hash of the content and
//! the removal of the waveform together with its track.

use std::path::Path;

use phairdj_core::TrackId;
use phairdj_library::{Library, SectionKind, StoredPhrase, CURRENT_VERSION};

/// The identifier of the track of the tests.
const TRACK_ID: &str = "44444444-5555-6666-7777-888888888888";

/// The hash of the content of the file of the tests.
const CONTENT_HASH: &str = "hash-of-the-file";

/// A database at version 7, written by the build before the waveform
/// cache existed.
///
/// The schema statements of the earlier versions are applied by the crate
/// itself, so the fixture cannot drift away from the real migration path.
fn version_seven_database(path: &Path) {
    let conn = rusqlite::Connection::open(path).expect("open");
    phairdj_library::apply_v1(&conn).expect("schema v1");
    phairdj_library::apply_v2(&conn).expect("schema v2");
    phairdj_library::apply_v3(&conn).expect("schema v3");
    phairdj_library::apply_v4(&conn).expect("schema v4");
    phairdj_library::apply_v5(&conn).expect("schema v5");
    phairdj_library::apply_v6(&conn).expect("schema v6");
    phairdj_library::apply_v7(&conn).expect("schema v7");

    conn.execute(
        "INSERT INTO tracks (
            id, path, title, artist, imported_at, analysis_state, stems_state,
            content_hash, loudness_lufs, peak_dbfs, true_peak_dbfs
         ) VALUES (
            '44444444-5555-6666-7777-888888888888', '/music/v7.flac', 'Song',
            'Artist', 5, 'done', 'pending', 'hash-of-the-file', -8.5, -1.2, -0.9
         )",
        [],
    )
    .expect("track");

    conn.execute(
        "INSERT INTO beatgrids (
            track_id, bpm, first_beat_frame, sample_rate,
            reliable, manual_override, content_hash, updated_at
         ) VALUES (
            '44444444-5555-6666-7777-888888888888', 128.0, 1024, 44100,
            1, 0, 'hash-of-the-file', 99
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
         VALUES (1, '44444444-5555-6666-7777-888888888888', 0, 1)",
        [],
    )
    .expect("membership");

    conn.execute(
        "INSERT INTO track_phrases (
            track_id, position_index, kind, label,
            start_seconds, end_seconds, start_frame, confidence
         ) VALUES (
            '44444444-5555-6666-7777-888888888888', 0, 'drop', 'Drop 1',
            0.0, 16.0, 0, 0.9
         )",
        [],
    )
    .expect("phrase");

    conn.execute_batch(
        "INSERT INTO schema_version (version) VALUES (7);
         PRAGMA user_version = 7;",
    )
    .expect("version");
}

/// The peaks of the tests: the lower and the upper bound of four bins.
fn peaks() -> Vec<f32> {
    vec![-0.5, 0.5, -0.25, 0.75, -1.0, 1.0, -0.125, 0.125]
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
// The migration to version 8
// ---------------------------------------------------------------------------

#[test]
fn a_database_at_version_seven_is_migrated_to_the_current_version() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_seven_database(&path);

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
fn the_migration_to_version_eight_keeps_the_data_of_version_seven() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_seven_database(&path);

    let library = Library::open(&path).expect("open");

    // The track, its beatgrid, its loudness, its crate and its phrase
    // are all still there.
    let track = library.get_track(track_id()).expect("the track is read");
    assert_eq!(track.title.as_deref(), Some("Song"));
    assert_eq!(track.loudness_lufs, Some(-8.5));
    assert_eq!(track.content_hash.as_deref(), Some(CONTENT_HASH));

    let beatgrid = library.get_beatgrid(track_id()).expect("the grid is read");
    let beatgrid = beatgrid.expect("the grid is there");
    assert_eq!(beatgrid.bpm, 128.0);
    assert_eq!(beatgrid.first_beat_frame, 1024);

    let phrases = library
        .phrases_for_track(track_id())
        .expect("the phrases are read");
    assert_eq!(phrases.len(), 1);
    assert_eq!(phrases[0].kind, SectionKind::Drop);
    assert_eq!(phrases[0].label, "Drop 1");
    assert_eq!(phrases[0].start_frame, 0);

    let conn = rusqlite::Connection::open(&path).expect("open");
    let crates: i64 = conn
        .query_row("SELECT COUNT(*) FROM crates", [], |row| row.get(0))
        .expect("crates");
    assert_eq!(crates, 1);
    let members: i64 = conn
        .query_row("SELECT COUNT(*) FROM crate_tracks", [], |row| row.get(0))
        .expect("members");
    assert_eq!(members, 1);
}

#[test]
fn the_migration_to_version_eight_can_be_applied_twice() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_seven_database(&path);

    let library = Library::open(&path).expect("open");
    library
        .set_waveform_peaks(track_id(), CONTENT_HASH, &peaks(), 44_100)
        .expect("the waveform is stored");

    // The second open applies the migration again; the table already
    // exists, so nothing is lost.
    let library = Library::open(&path).expect("open again");
    let stored = library
        .waveform_peaks_for_track(track_id(), CONTENT_HASH)
        .expect("the waveform is read");
    assert_eq!(stored.expect("the waveform is there").0, peaks());
}

// ---------------------------------------------------------------------------
// The cache of the waveform
// ---------------------------------------------------------------------------

#[test]
fn a_stored_waveform_comes_back_as_it_went_in() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track) = library_with_track(dir.path());

    library
        .set_waveform_peaks(track, CONTENT_HASH, &peaks(), 44_100)
        .expect("the waveform is stored");

    let stored = library
        .waveform_peaks_for_track(track, CONTENT_HASH)
        .expect("the waveform is read");

    let (stored_peaks, sample_rate) = stored.expect("the waveform is there");
    assert_eq!(stored_peaks, peaks());
    assert_eq!(sample_rate, 44_100);
}

#[test]
fn a_waveform_of_another_version_of_the_file_is_not_handed_out() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track) = library_with_track(dir.path());

    library
        .set_waveform_peaks(track, CONTENT_HASH, &peaks(), 44_100)
        .expect("the waveform is stored");

    // The file changed since the waveform was computed: the cache does
    // not belong to the file any more.
    let stored = library
        .waveform_peaks_for_track(track, "hash-of-another-file")
        .expect("the waveform is read");
    assert!(stored.is_none(), "a stale waveform must not be handed out");
}

#[test]
fn a_track_without_a_waveform_has_none() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track) = library_with_track(dir.path());

    let stored = library
        .waveform_peaks_for_track(track, CONTENT_HASH)
        .expect("the waveform is read");
    assert!(stored.is_none());
}

#[test]
fn a_waveform_leaves_the_library_with_its_track() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track) = library_with_track(dir.path());

    library
        .set_waveform_peaks(track, CONTENT_HASH, &peaks(), 44_100)
        .expect("the waveform is stored");

    library.delete(track).expect("the track is deleted");

    let conn = rusqlite::Connection::open(dir.path().join("library.db")).expect("open");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM track_waveforms", [], |row| row.get(0))
        .expect("rows");
    assert_eq!(rows, 0, "the waveform must go with its track");
}

#[test]
fn a_waveform_of_an_unknown_track_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, _track) = library_with_track(dir.path());

    let unknown = TrackId::parse("99999999-9999-9999-9999-999999999999").expect("an identifier");
    let stored = library.set_waveform_peaks(unknown, CONTENT_HASH, &peaks(), 44_100);
    assert!(
        stored.is_err(),
        "a waveform without a track must be refused"
    );
}

#[test]
fn a_waveform_with_an_odd_number_of_values_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library, track) = library_with_track(dir.path());

    let stored = library.set_waveform_peaks(track, CONTENT_HASH, &[0.5, 0.25, 1.0], 44_100);
    assert!(stored.is_err(), "the peaks must come in pairs");
}

// ---------------------------------------------------------------------------
// The helper
// ---------------------------------------------------------------------------

/// The identifier of the track of the fixture.
fn track_id() -> TrackId {
    TrackId::parse(TRACK_ID).expect("the identifier of the track")
}

/// The phrase of the fixture, kept here so that the shape of the stored
/// phrase is documented next to the tests that read it.
#[allow(dead_code)]
fn phrase(track: TrackId) -> StoredPhrase {
    StoredPhrase {
        track_id: track,
        position_index: 0,
        kind: SectionKind::Drop,
        label: "Drop 1".to_string(),
        start_seconds: 0.0,
        end_seconds: 16.0,
        start_frame: 0,
        confidence: 0.9,
    }
}
