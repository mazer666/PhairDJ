// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the hot cue points of a track in the library
//! (DECK-003).
//!
//! The tests cover the migration to schema version 9, the round trip of
//! the eight slots and the removal of the cue points when the track
//! leaves the library.  The migration to schema version 10 — the sample
//! rate and the colour of a cue point — is covered as well.

use phairdj_core::TrackId;
use phairdj_library::{
    apply_v2, apply_v5, apply_v6, apply_v7, apply_v8, apply_v9, Library, StoredHotCue, Track,
    CURRENT_VERSION, DEFAULT_CUE_SAMPLE_RATE, HOT_CUE_SLOTS, SCHEMA_V1, SCHEMA_V3,
};

/// A database at version 8, written by the build before the hot cue
/// points existed.
///
/// The database holds one track with everything the user owns: a crate,
/// a beatgrid, a loudness measurement, phrases and a cached waveform.
fn version_eight_database(path: &std::path::Path) -> TrackId {
    let track_id = TrackId::parse("44444444-5555-6666-7777-888888888888").expect("the id");

    let conn = rusqlite::Connection::open(path).expect("open");
    conn.execute_batch(SCHEMA_V1).expect("schema v1");
    apply_v2(&conn).expect("schema v2");
    conn.execute_batch(SCHEMA_V3).expect("schema v3");
    phairdj_library::apply_v4(&conn).expect("schema v4");
    apply_v5(&conn).expect("schema v5");
    apply_v6(&conn).expect("schema v6");
    apply_v7(&conn).expect("schema v7");
    apply_v8(&conn).expect("schema v8");

    conn.execute(
        "INSERT INTO tracks (
            id, path, title, artist, imported_at, analysis_state, stems_state,
            content_hash, loudness_lufs, peak_dbfs, true_peak_dbfs
         ) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
        rusqlite::params![
            track_id.to_string(),
            "/music/v8.flac",
            "Blue Monday",
            "Artist",
            11_i64,
            "done",
            "pending",
            "hash-of-v8",
            -7.5_f64,
            -1.2_f64,
            -0.9_f64,
        ],
    )
    .expect("the track is inserted");

    conn.execute(
        "INSERT INTO beatgrids (
            track_id, bpm, first_beat_frame, sample_rate,
            reliable, manual_override, content_hash, updated_at
         ) VALUES (?,?,?,?,?,?,?,?)",
        rusqlite::params![
            track_id.to_string(),
            128.0_f64,
            44_100_i64,
            44_100_i64,
            1_i64,
            0_i64,
            "hash-of-v8",
            1_767_225_600_000_i64,
        ],
    )
    .expect("the beatgrid is inserted");

    conn.execute(
        "INSERT INTO track_phrases (
            track_id, position_index, kind, label,
            start_seconds, end_seconds, start_frame, confidence
         ) VALUES (?,?,?,?,?,?,?,?)",
        rusqlite::params![
            track_id.to_string(),
            0_i64,
            "intro",
            "Intro",
            0.0_f64,
            16.0_f64,
            0_i64,
            0.9_f64,
        ],
    )
    .expect("the phrase is inserted");

    conn.execute(
        "INSERT INTO track_waveforms (
            track_id, content_hash, peaks_blob, sample_rate, updated_at
         ) VALUES (?,?,?,?,?)",
        rusqlite::params![
            track_id.to_string(),
            "hash-of-v8",
            vec![0_u8, 0, 128, 63],
            44_100_i64,
            "2026-01-01T00:00:00Z",
        ],
    )
    .expect("the waveform is inserted");

    conn.execute_batch(
        "INSERT INTO schema_version (version) VALUES (8);
         PRAGMA user_version = 8;",
    )
    .expect("version");

    track_id
}

#[test]
fn the_migration_to_version_nine_keeps_the_data_of_version_eight() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let track_id = version_eight_database(&path);

    let library = Library::open(&path).expect("open");

    // The tracks of the user are still there.
    assert_eq!(library.count().expect("count"), 1);
    let tracks = library.recent(10).expect("recent");
    assert_eq!(tracks[0].path, "/music/v8.flac");
    assert_eq!(tracks[0].title.as_deref(), Some("Blue Monday"));

    // The crates of the user are still there.
    assert!(
        !library.list_smart_crates().expect("listed").is_empty(),
        "the smart crates must survive"
    );
    assert!(library.list_crates().expect("listed").is_empty());

    // The measurements of the user are still there.
    let track = library.get_track(track_id).expect("the track is read");
    assert_eq!(track.loudness_lufs, Some(-7.5));
    assert_eq!(track.peak_dbfs, Some(-1.2));
    assert_eq!(track.true_peak_dbfs, Some(-0.9));

    let phrases = library
        .phrases_for_track(track_id)
        .expect("the phrases are read");
    assert_eq!(phrases.len(), 1);
    assert_eq!(phrases[0].label, "Intro");

    assert!(library
        .waveform_peaks_for_track(track_id, "hash-of-v8")
        .expect("the waveform is read")
        .is_some());

    let grid = library
        .get_beatgrid(track_id)
        .expect("the beatgrid is read")
        .expect("the beatgrid must survive");
    assert_eq!(grid.bpm, 128.0);

    // The version moved on, and the new table is there.
    let version: i64 = rusqlite::Connection::open(&path)
        .expect("open")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("user version");
    assert_eq!(version, CURRENT_VERSION);
    assert_eq!(CURRENT_VERSION, 10);
}

#[test]
fn the_migration_to_version_nine_creates_the_table_of_the_hot_cues() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_eight_database(&path);

    let library = Library::open(&path).expect("open");
    let track_id = library.recent(10).expect("recent")[0].id;

    let conn = rusqlite::Connection::open(&path).expect("open");
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .expect("prepare")
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<rusqlite::Result<Vec<String>>>()
        .expect("rows");
    assert!(tables.contains(&"track_hot_cues".to_string()), "{tables:?}");

    // The cue points of the user are created empty.
    assert!(library
        .hot_cues_for_track(track_id)
        .expect("the cue points are read")
        .is_empty());
}

#[test]
fn the_migration_to_version_nine_is_idempotent() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_eight_database(&path);

    Library::open(&path).expect("open");
    Library::open(&path).expect("open again");

    let conn = rusqlite::Connection::open(&path).expect("open");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
        .expect("count");
    assert_eq!(rows, 1);
}

#[test]
fn a_hot_cue_point_survives_a_restart_of_the_library() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let track_id = {
        let library = Library::open(&path).expect("open");
        let track = Track::new_from_path("/music/song.flac");
        let track_id = library.insert_track(&track).expect("the track is stored");
        library
            .set_hot_cue(
                track_id,
                &StoredHotCue::new(2, 44_100 * 30).with_label("Drop"),
            )
            .expect("the cue point is stored");
        track_id
    };

    // A new handle on the same database: this is what a restart of the
    // application looks like to the library.
    let library = Library::open(&path).expect("open again");
    let cues = library
        .hot_cues_for_track(track_id)
        .expect("the cue points are read");

    assert_eq!(cues.len(), 1);
    assert_eq!(cues[0].slot, 2);
    assert_eq!(cues[0].frame, 44_100 * 30);
    assert_eq!(cues[0].label.as_deref(), Some("Drop"));
}

#[test]
fn the_eight_slots_of_a_track_hold_their_own_cue_point() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let library = Library::open(&path).expect("open");
    let track = Track::new_from_path("/music/song.flac");
    let track_id = library.insert_track(&track).expect("the track is stored");

    for slot in 0..HOT_CUE_SLOTS {
        library
            .set_hot_cue(
                track_id,
                &StoredHotCue::new(slot, 1_000 * (slot as u64 + 1)),
            )
            .expect("the cue point is stored");
    }

    let cues = library
        .hot_cues_for_track(track_id)
        .expect("the cue points are read");

    assert_eq!(cues.len(), HOT_CUE_SLOTS as usize);
    for (index, cue) in cues.iter().enumerate() {
        assert_eq!(cue.slot, index as u8);
        assert_eq!(cue.frame, 1_000 * (index as u64 + 1));
    }
}

#[test]
fn a_cue_point_that_is_stored_again_replaces_the_old_one() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let library = Library::open(&path).expect("open");
    let track = Track::new_from_path("/music/song.flac");
    let track_id = library.insert_track(&track).expect("the track is stored");

    library
        .set_hot_cue(track_id, &StoredHotCue::new(0, 1_000))
        .expect("the cue point is stored");
    library
        .set_hot_cue(track_id, &StoredHotCue::new(0, 2_000).with_label("Intro"))
        .expect("the cue point is stored again");

    let cues = library
        .hot_cues_for_track(track_id)
        .expect("the cue points are read");

    assert_eq!(cues.len(), 1);
    assert_eq!(cues[0].frame, 2_000);
    assert_eq!(cues[0].label.as_deref(), Some("Intro"));
}

#[test]
fn a_cleared_cue_point_is_gone() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let library = Library::open(&path).expect("open");
    let track = Track::new_from_path("/music/song.flac");
    let track_id = library.insert_track(&track).expect("the track is stored");

    library
        .set_hot_cue(track_id, &StoredHotCue::new(1, 1_000))
        .expect("the cue point is stored");

    assert!(library
        .clear_hot_cue(track_id, 1)
        .expect("the cue point is cleared"));
    assert!(
        !library
            .clear_hot_cue(track_id, 1)
            .expect("the cue point is cleared"),
        "a cue point that is gone is not found a second time"
    );

    assert!(library
        .hot_cues_for_track(track_id)
        .expect("the cue points are read")
        .is_empty());
}

#[test]
fn a_slot_outside_of_the_eight_slots_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let library = Library::open(&path).expect("open");
    let track = Track::new_from_path("/music/song.flac");
    let track_id = library.insert_track(&track).expect("the track is stored");

    let error = library
        .set_hot_cue(track_id, &StoredHotCue::new(HOT_CUE_SLOTS, 1_000))
        .expect_err("the slot must be refused");
    assert!(error.to_string().contains("slot"), "{error}");

    let error = library
        .clear_hot_cue(track_id, HOT_CUE_SLOTS)
        .expect_err("the slot must be refused");
    assert!(error.to_string().contains("slot"), "{error}");

    assert!(library
        .hot_cues_for_track(track_id)
        .expect("the cue points are read")
        .is_empty());
}

#[test]
fn the_cue_points_of_a_track_leave_the_library_with_the_track() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let library = Library::open(&path).expect("open");
    let track = Track::new_from_path("/music/song.flac");
    let track_id = library.insert_track(&track).expect("the track is stored");

    library
        .set_hot_cue(track_id, &StoredHotCue::new(0, 1_000))
        .expect("the cue point is stored");
    assert_eq!(
        library
            .hot_cues_for_track(track_id)
            .expect("the cue points are read")
            .len(),
        1
    );

    library.delete(track_id).expect("the track is deleted");

    // The foreign key cascades the removal: no dangling cue point is
    // left behind.
    assert!(library
        .hot_cues_for_track(track_id)
        .expect("the cue points are read")
        .is_empty());
}

#[test]
fn a_cue_point_of_a_track_the_library_does_not_know_is_refused() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");

    let library = Library::open(&path).expect("open");
    let unknown = TrackId::new();

    library
        .set_hot_cue(unknown, &StoredHotCue::new(0, 1_000))
        .expect_err("the cue point must be refused");
}

/// A database at version 9, written by the build before the sample rate
/// and the colour of a cue point existed.
///
/// The database holds one track with two cue points: one with a name
/// and one without.
fn version_nine_database(path: &std::path::Path) -> TrackId {
    let track_id = TrackId::parse("99999999-8888-7777-6666-555555555555").expect("the id");

    let conn = rusqlite::Connection::open(path).expect("open");
    conn.execute_batch(SCHEMA_V1).expect("schema v1");
    apply_v2(&conn).expect("schema v2");
    conn.execute_batch(SCHEMA_V3).expect("schema v3");
    phairdj_library::apply_v4(&conn).expect("schema v4");
    apply_v5(&conn).expect("schema v5");
    apply_v6(&conn).expect("schema v6");
    apply_v7(&conn).expect("schema v7");
    apply_v8(&conn).expect("schema v8");
    apply_v9(&conn).expect("schema v9");

    conn.execute(
        "INSERT INTO tracks (id, path, imported_at, analysis_state, stems_state)
         VALUES (?,?,?,?,?)",
        rusqlite::params![
            track_id.to_string(),
            "/music/v9.flac",
            11_i64,
            "done",
            "pending",
        ],
    )
    .expect("the track is inserted");

    conn.execute(
        "INSERT INTO track_hot_cues (track_id, slot, frame, label, updated_at)
         VALUES (?,?,?,?,?)",
        rusqlite::params![track_id.to_string(), 1_i64, 44_100_i64, Some("Drop"), 1_i64],
    )
    .expect("the cue point is inserted");

    conn.execute(
        "INSERT INTO track_hot_cues (track_id, slot, frame, label, updated_at)
         VALUES (?,?,?,?,?)",
        rusqlite::params![track_id.to_string(), 4_i64, 96_000_i64, None::<&str>, 1_i64],
    )
    .expect("the cue point is inserted");

    conn.execute_batch(
        "INSERT INTO schema_version (version) VALUES (9);
         PRAGMA user_version = 9;",
    )
    .expect("version");

    track_id
}

#[test]
fn the_migration_to_version_ten_keeps_the_cue_points_of_version_nine() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    let track_id = version_nine_database(&path);

    let library = Library::open(&path).expect("open");
    let cues = library
        .hot_cues_for_track(track_id)
        .expect("the cue points are read");

    assert_eq!(cues.len(), 2);
    assert_eq!(cues[0].slot, 1);
    assert_eq!(cues[0].frame, 44_100);
    assert_eq!(cues[0].label.as_deref(), Some("Drop"));
    assert_eq!(cues[0].sample_rate, DEFAULT_CUE_SAMPLE_RATE);
    assert_eq!(cues[0].color_slot, None);
    assert_eq!(cues[1].slot, 4);
    assert_eq!(cues[1].frame, 96_000);
    assert_eq!(cues[1].label, None);
    assert_eq!(cues[1].sample_rate, DEFAULT_CUE_SAMPLE_RATE);
    assert_eq!(cues[1].color_slot, None);
}

#[test]
fn the_migration_to_version_ten_adds_the_columns_to_the_table_of_the_cue_points() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let path = dir.path().join("library.db");
    version_nine_database(&path);

    Library::open(&path).expect("open");

    let conn = rusqlite::Connection::open(&path).expect("open");
    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(track_hot_cues)")
        .expect("prepare")
        .query_map([], |row| row.get::<_, String>(1))
        .expect("query")
        .collect::<rusqlite::Result<Vec<String>>>()
        .expect("rows");
    assert!(columns.contains(&"sample_rate".to_string()), "{columns:?}");
    assert!(columns.contains(&"color_slot".to_string()), "{columns:?}");
}
