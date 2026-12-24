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

use phairdj_core::{Result, TrackId};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

use crate::connect::{Library, LibraryError};
use crate::schema::SchemaError;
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

// ---------------------------------------------------------------------------
// A stored hot cue
// ---------------------------------------------------------------------------

/// One hot cue point of a track, as it is stored in the database.
///
/// The cue point carries the frame it sits at and, when the user gave
/// the pad a name, the label of the pad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredHotCue {
    /// The slot of the cue point, from zero to seven.
    pub slot: u8,
    /// The frame the cue point sits at.
    pub frame: u64,
    /// The name the user gave the pad, when the pad has one.
    pub label: Option<String>,
}

impl StoredHotCue {
    /// Map a row of the `track_hot_cues` table to a cue point.
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            slot: row.get::<_, i64>(0)? as u8,
            frame: row.get::<_, i64>(1)? as u64,
            label: row.get(2)?,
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
    /// keeps one cue point, not two.  The name of the pad is stored
    /// next to the frame.
    ///
    /// A slot outside of the eight slots of a track is refused, and a
    /// track that is not in the library is refused as well: the foreign
    /// key of the table keeps the cue points with the track they belong
    /// to.
    pub fn set_hot_cue(
        &self,
        track_id: TrackId,
        slot: u8,
        frame: u64,
        label: Option<&str>,
    ) -> Result<()> {
        if slot >= HOT_CUE_SLOTS {
            return Err(LibraryError::InvalidHotCue {
                detail: format!(
                    "the slot {slot} is not one of the {HOT_CUE_SLOTS} slots of a track"
                ),
            }
            .into());
        }

        // SQLite stores the integers as 64-bit signed values; the frame
        // of the domain type is unsigned, so the conversion happens at
        // the boundary of the database.
        let frame = i64::try_from(frame).map_err(|_| LibraryError::InvalidHotCue {
            detail: format!("the frame {frame} does not fit into the database"),
        })?;

        let updated_at = now_timestamp();

        self.conn()
            .execute(
                "INSERT INTO track_hot_cues (track_id, slot, frame, label, updated_at)
                 VALUES (?,?,?,?,?)
                 ON CONFLICT(track_id, slot) DO UPDATE SET
                    frame = excluded.frame,
                    label = excluded.label,
                    updated_at = excluded.updated_at",
                params![track_id.to_string(), slot as i64, frame, label, updated_at,],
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
                "SELECT slot, frame, label FROM track_hot_cues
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
            .set_hot_cue(track_id, 3, 44_100, Some("Drop"))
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
    fn a_slot_outside_of_the_eight_slots_is_refused() {
        let dir = tempdir().expect("tmpdir");
        let (library, track_id) = library_with_track(dir.path());

        let error = library
            .set_hot_cue(track_id, HOT_CUE_SLOTS, 1, None)
            .expect_err("the slot must be refused");
        assert!(error.to_string().contains("slot"), "{error}");
    }
}
