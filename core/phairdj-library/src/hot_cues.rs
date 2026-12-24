// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! hot_cues.rs — the hot cue points of a track in the database (DECK-003).
//!
//! Acceptance criterion DECK-003.3: the eight cue points of a track
//! survive a restart of the application, and the restored values are
//! equal to the stored ones for all eight slots.
//!
//! The cue points belong to the *track*, not to the session: they are
//! stored in a table of their own, and every row of the table names the
//! slot it belongs to.  The foreign key cascades the removal, so a track
//! that leaves the library takes its cue points with it and no dangling
//! cue point is left behind.
//!
//! A track has eight slots and no more: a slot outside of them is
//! refused, so a mistake in the interface cannot write a ninth pad into
//! the library.
//!
//! A cue point remembers the sample rate its frame was counted in
//! (schema version 10): a frame is a number of samples, and the number
//! of samples of a second depends on the sample rate of the engine.  A
//! cue point that was set on a 44 100 Hz deck therefore has to be
//! counted again before it lands on a 48 000 Hz deck.

use phairdj_core::{Result, TrackId};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

use crate::connect::{Library, LibraryError};
use crate::schema::{self, SchemaError};
use crate::timestamp::now_timestamp;

// ---------------------------------------------------------------------------
// The schema of the hot cue points
// ---------------------------------------------------------------------------

/// The number of hot cue slots a track has.
///
/// The slots are numbered from zero to seven: the slot of the number
/// zero is the first pad of the interface.
pub const HOT_CUE_SLOTS: u8 = 8;

/// Version 9 statements: the table of the hot cue points.
///
/// The table is additive: a library of an older build keeps every track
/// it already has, and the cue points of the user are created empty.
///
/// The pair of the track and the slot is the key of a row: a track has
/// one cue point per slot, and storing a cue point again replaces the
/// one that was there.
pub const SCHEMA_V9: &str = r#"
CREATE TABLE IF NOT EXISTS track_hot_cues (
    track_id   TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    slot       INTEGER NOT NULL,
    frame      INTEGER NOT NULL,
    label      TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (track_id, slot)
);
"#;

/// Version 9: add the table of the hot cue points.
///
/// The statements are idempotent, so the migration can be applied to a
/// database that already carries the table.
pub fn apply_v9(conn: &Connection) -> std::result::Result<(), SchemaError> {
    conn.execute_batch(SCHEMA_V9)?;
    Ok(())
}

/// The sample rate a cue point is counted in when nothing else is known.
///
/// A cue point of a library of version 9 was counted in 44 100 Hz: the
/// migration gives it that rate, so the frame of the user keeps its
/// place on a deck that runs at 44 100 Hz.
pub const DEFAULT_CUE_SAMPLE_RATE: u32 = 44_100;

/// Version 10 statements: the sample rate and the colour of a cue point.
///
/// The sample rate is the rate the frame of the cue point was counted
/// in; the colour slot is the colour the user chose for the pad, when
/// the colour of the pad is not the one the user wants.
///
/// `ALTER TABLE ADD COLUMN` has no `IF NOT EXISTS` clause in SQLite,
/// and a column that carries a default may not be added to a table
/// with rows without that default — which is why the columns are
/// added one by one and only when they are missing.
pub const SCHEMA_V10: &str = r#"
ALTER TABLE track_hot_cues ADD COLUMN sample_rate INTEGER NOT NULL DEFAULT 44100;
ALTER TABLE track_hot_cues ADD COLUMN color_slot INTEGER;
"#;

/// The columns of the `track_hot_cues` table that version 10 owns.
const V10_HOT_CUE_COLUMNS: &[(&str, &str)] = &[
    ("sample_rate", "INTEGER NOT NULL DEFAULT 44100"),
    ("color_slot", "INTEGER"),
];

/// Version 10: add the sample rate and the colour slot to the cue points.
///
/// The migration is idempotent: a database that already carries the
/// columns is left alone.  The cue points of the user keep their frame
/// and their name; the cue points that carry no sample rate yet get the
/// default rate of the library.
pub fn apply_v10(conn: &Connection) -> std::result::Result<(), SchemaError> {
    let existing = schema::table_columns(conn, "track_hot_cues")?;
    for (name, clause) in V10_HOT_CUE_COLUMNS {
        if !existing.iter().any(|column| column == name) {
            conn.execute_batch(&format!(
                "ALTER TABLE track_hot_cues ADD COLUMN {name} {clause}"
            ))?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// A stored hot cue
// ---------------------------------------------------------------------------

/// One hot cue point of a track, as it is stored in the database.
///
/// The cue point carries the frame it sits at and, when the user gave
/// the pad a name, the label of the pad.  It also carries the sample
/// rate the frame was counted in: the frame of a cue point is a number
/// of samples, and a second holds another number of samples on another
/// sample rate.  The colour slot is the colour the user chose for the
/// pad; a pad without a chosen colour keeps the colour of its slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredHotCue {
    /// The slot of the cue point, from zero to seven.
    pub slot: u8,
    /// The frame the cue point sits at.
    pub frame: u64,
    /// The name the user gave the pad, when the pad has one.
    pub label: Option<String>,
    /// The sample rate the frame was counted in.
    pub sample_rate: u32,
    /// The colour slot the user chose for the pad, when the user chose one.
    pub color_slot: Option<u8>,
}

impl StoredHotCue {
    /// A cue point without a name, counted in the default sample rate.
    ///
    /// The builder methods below add the name, the sample rate and the
    /// colour; a cue point that is built this way is the one a pad of a
    /// deck holds before the user touches it.
    pub fn new(slot: u8, frame: u64) -> Self {
        Self {
            slot,
            frame,
            label: None,
            sample_rate: DEFAULT_CUE_SAMPLE_RATE,
            color_slot: None,
        }
    }

    /// The cue point with the name the user gave the pad.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The cue point counted in the given sample rate.
    pub fn with_sample_rate(mut self, sample_rate: u32) -> Self {
        self.sample_rate = sample_rate;
        self
    }

    /// The cue point in the colour slot the user chose.
    pub fn with_color_slot(mut self, color_slot: u8) -> Self {
        self.color_slot = Some(color_slot);
        self
    }

    /// Map a row of the `track_hot_cues` table to a cue point.
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let sample_rate = row.get::<_, i64>(3)?;
        let color_slot = row.get::<_, Option<i64>>(4)?;

        Ok(Self {
            slot: row.get::<_, i64>(0)? as u8,
            frame: row.get::<_, i64>(1)? as u64,
            label: row.get(2)?,
            // A rate that a database of an older build does not know is
            // the default rate: the frame of the user keeps its place.
            sample_rate: if sample_rate > 0 {
                sample_rate as u32
            } else {
                DEFAULT_CUE_SAMPLE_RATE
            },
            color_slot: color_slot.map(|slot| slot as u8),
        })
    }
}

// ---------------------------------------------------------------------------
// The hot cue points of the library
// ---------------------------------------------------------------------------

impl Library {
    /// Store the hot cue point of a track.
    ///
    /// The cue point of a slot is replaced: a pad that is pressed again
    /// keeps one cue point, not two.  The name of the pad, the sample
    /// rate the frame was counted in and the colour the user chose are
    /// stored next to the frame.
    ///
    /// A slot outside of the eight slots of a track is refused, a frame
    /// that does not fit into the database is refused, and a track that
    /// is not in the library is refused as well: the foreign key of the
    /// table keeps the cue points with the track they belong to.
    pub fn set_hot_cue(&self, track_id: TrackId, cue: &StoredHotCue) -> Result<()> {
        if cue.slot >= HOT_CUE_SLOTS {
            return Err(LibraryError::InvalidHotCue {
                detail: format!(
                    "the slot {} is not one of the {HOT_CUE_SLOTS} slots of a track",
                    cue.slot
                ),
            }
            .into());
        }

        if cue.sample_rate == 0 {
            return Err(LibraryError::InvalidHotCue {
                detail: "the sample rate of a cue point must not be zero".to_string(),
            }
            .into());
        }

        // SQLite stores the integers as 64-bit signed values; the frame
        // of the domain type is unsigned, so the conversion happens at
        // the boundary of the database.
        let frame = i64::try_from(cue.frame).map_err(|_| LibraryError::InvalidHotCue {
            detail: format!("the frame {} does not fit into the database", cue.frame),
        })?;

        let updated_at = now_timestamp();

        self.conn()
            .execute(
                "INSERT INTO track_hot_cues (
                    track_id, slot, frame, label, sample_rate, color_slot, updated_at
                 )
                 VALUES (?,?,?,?,?,?,?)
                 ON CONFLICT(track_id, slot) DO UPDATE SET
                    frame = excluded.frame,
                    label = excluded.label,
                    sample_rate = excluded.sample_rate,
                    color_slot = excluded.color_slot,
                    updated_at = excluded.updated_at",
                params![
                    track_id.to_string(),
                    cue.slot as i64,
                    frame,
                    cue.label.as_deref(),
                    cue.sample_rate as i64,
                    cue.color_slot.map(|slot| slot as i64),
                    updated_at,
                ],
            )
            .map_err(LibraryError::Sqlite)?;

        Ok(())
    }

    /// Remove the hot cue point of a slot of a track.
    ///
    /// The answer says whether a cue point was found and removed.
    pub fn clear_hot_cue(&self, track_id: TrackId, slot: u8) -> Result<bool> {
        if slot >= HOT_CUE_SLOTS {
            return Err(LibraryError::InvalidHotCue {
                detail: format!(
                    "the slot {slot} is not one of the {HOT_CUE_SLOTS} slots of a track"
                ),
            }
            .into());
        }

        let removed = self
            .conn()
            .execute(
                "DELETE FROM track_hot_cues WHERE track_id = ? AND slot = ?",
                params![track_id.to_string(), slot as i64],
            )
            .map_err(LibraryError::Sqlite)?;

        Ok(removed > 0)
    }

    /// The hot cue points of a track, in the order of the slots.
    ///
    /// The list is empty when the track has no cue point: a track that
    /// was never cued has none.
    pub fn hot_cues_for_track(&self, track_id: TrackId) -> Result<Vec<StoredHotCue>> {
        let mut statement = self
            .conn()
            .prepare(
                "SELECT slot, frame, label, sample_rate, color_slot FROM track_hot_cues
                  WHERE track_id = ?
                  ORDER BY slot",
            )
            .map_err(LibraryError::Sqlite)?;

        let rows = statement
            .query_map(params![track_id.to_string()], StoredHotCue::from_row)
            .map_err(LibraryError::Sqlite)?;

        let mut cues = Vec::new();
        for row in rows {
            cues.push(row.map_err(LibraryError::Sqlite)?);
        }
        Ok(cues)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::Library;
    use crate::schema::Track;
    use tempfile::tempdir;

    /// A library with one track in it.
    fn library_with_track(directory: &std::path::Path) -> (Library, TrackId) {
        let library = Library::open(directory.join("library.db")).expect("the library opens");
        let track = Track::new_from_path("/music/song.flac");
        let track_id = library.insert_track(&track).expect("the track is stored");
        (library, track_id)
    }

    #[test]
    fn a_track_has_eight_hot_cue_slots() {
        assert_eq!(HOT_CUE_SLOTS, 8);
    }

    #[test]
    fn a_stored_cue_point_comes_back_as_it_went_in() {
        let dir = tempdir().expect("tmpdir");
        let (library, track_id) = library_with_track(dir.path());

        library
            .set_hot_cue(track_id, &StoredHotCue::new(3, 44_100).with_label("Drop"))
            .expect("the cue point is stored");

        let cues = library
            .hot_cues_for_track(track_id)
            .expect("the cue points are read");

        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].slot, 3);
        assert_eq!(cues[0].frame, 44_100);
        assert_eq!(cues[0].label.as_deref(), Some("Drop"));
    }

    #[test]
    fn the_sample_rate_and_the_colour_of_a_cue_point_survive_the_store() {
        let dir = tempdir().expect("tmpdir");
        let (library, track_id) = library_with_track(dir.path());

        library
            .set_hot_cue(
                track_id,
                &StoredHotCue::new(1, 48_000)
                    .with_label("Vocal")
                    .with_sample_rate(48_000)
                    .with_color_slot(5),
            )
            .expect("the cue point is stored");

        let cues = library
            .hot_cues_for_track(track_id)
            .expect("the cue points are read");

        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].sample_rate, 48_000);
        assert_eq!(cues[0].color_slot, Some(5));
        assert_eq!(cues[0].label.as_deref(), Some("Vocal"));
    }

    #[test]
    fn a_cue_point_without_a_sample_rate_is_stored_in_the_default_rate() {
        let dir = tempdir().expect("tmpdir");
        let (library, track_id) = library_with_track(dir.path());

        library
            .set_hot_cue(track_id, &StoredHotCue::new(0, 1_000))
            .expect("the cue point is stored");

        let cues = library
            .hot_cues_for_track(track_id)
            .expect("the cue points are read");

        assert_eq!(cues[0].sample_rate, DEFAULT_CUE_SAMPLE_RATE);
        assert_eq!(cues[0].color_slot, None);
    }

    #[test]
    fn a_slot_outside_of_the_eight_slots_is_refused() {
        let dir = tempdir().expect("tmpdir");
        let (library, track_id) = library_with_track(dir.path());

        let error = library
            .set_hot_cue(track_id, &StoredHotCue::new(HOT_CUE_SLOTS, 1))
            .expect_err("the slot must be refused");
        assert!(error.to_string().contains("slot"), "{error}");
    }

    #[test]
    fn a_cue_point_without_a_sample_rate_is_refused() {
        let dir = tempdir().expect("tmpdir");
        let (library, track_id) = library_with_track(dir.path());

        let error = library
            .set_hot_cue(track_id, &StoredHotCue::new(0, 1).with_sample_rate(0))
            .expect_err("the sample rate must be refused");
        assert!(error.to_string().contains("sample rate"), "{error}");
    }

    #[test]
    fn the_migration_of_version_10_keeps_the_cue_points_of_version_9() {
        let dir = tempdir().expect("tmpdir");
        let path = dir.path().join("library.db");

        // A library of version 9: every migration up to version 9, the
        // table of the cue points without the sample rate and without
        // the colour slot.
        let conn = Connection::open(&path).expect("the database opens");
        crate::schema::apply_v1(&conn).expect("the baseline tables are applied");
        crate::schema::apply_v2(&conn).expect("the content hash columns are applied");
        crate::schema::apply_v3(&conn).expect("the beatgrid table is applied");
        crate::schema::apply_v4(&conn).expect("the loudness columns are applied");
        crate::smart_crates_store::apply_v5(&conn).expect("the smart crates are applied");
        crate::manual_crates_store::apply_v6(&conn).expect("the manual crates are applied");
        crate::phrases::apply_v7(&conn).expect("the phrases are applied");
        crate::waveforms::apply_v8(&conn).expect("the waveforms are applied");
        crate::hot_cues::apply_v9(&conn).expect("the table of the cue points is applied");
        conn.pragma_update(None, "user_version", 9)
            .expect("the version is marked");

        let track = Track::new_from_path("/music/song.flac");
        conn.execute(
            "INSERT INTO tracks (id, path, imported_at, analysis_state, stems_state)
             VALUES (?,?,?,?,?)",
            params![
                track.id.to_string(),
                track.path,
                0_i64,
                "pending",
                "pending"
            ],
        )
        .expect("the track is stored");
        conn.execute(
            "INSERT INTO track_hot_cues (track_id, slot, frame, label, updated_at)
             VALUES (?,?,?,?,?)",
            params![track.id.to_string(), 2_i64, 44_100_i64, Some("Drop"), 1_i64],
        )
        .expect("the cue point is stored");
        conn.execute(
            "INSERT INTO track_hot_cues (track_id, slot, frame, label, updated_at)
             VALUES (?,?,?,?,?)",
            params![track.id.to_string(), 5_i64, 12_345_i64, None::<&str>, 1_i64],
        )
        .expect("the cue point is stored");
        drop(conn);

        // The library opens the database and applies the migration of
        // version 10.
        let library = Library::open(&path).expect("the library opens");
        let cues = library
            .hot_cues_for_track(track.id)
            .expect("the cue points are read");

        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].slot, 2);
        assert_eq!(cues[0].frame, 44_100);
        assert_eq!(cues[0].label.as_deref(), Some("Drop"));
        assert_eq!(cues[0].sample_rate, DEFAULT_CUE_SAMPLE_RATE);
        assert_eq!(cues[0].color_slot, None);
        assert_eq!(cues[1].slot, 5);
        assert_eq!(cues[1].frame, 12_345);
        assert_eq!(cues[1].label, None);
        assert_eq!(cues[1].sample_rate, DEFAULT_CUE_SAMPLE_RATE);
        assert_eq!(cues[1].color_slot, None);
    }

    #[test]
    fn the_migration_of_version_10_can_be_applied_twice() {
        let dir = tempdir().expect("tmpdir");
        let path = dir.path().join("library.db");

        let conn = Connection::open(&path).expect("the database opens");
        crate::schema::apply_v1(&conn).expect("the baseline tables are applied");
        crate::hot_cues::apply_v9(&conn).expect("the table of version 9 is applied");

        apply_v10(&conn).expect("the migration of version 10 is applied");
        apply_v10(&conn).expect("the migration of version 10 is applied again");
    }
}
