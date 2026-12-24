// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! manual_crates_store.rs — the manual crates in the database.
//!
//! The module owns the tables of the crates, the migration that writes
//! them and every statement that reads or writes a crate.
//!
//! The membership of a crate lives in its own table, so that a track can
//! belong to many crates.  Both foreign keys of the membership cascade:
//! a crate that is deleted takes its tracks with it, and a track that
//! leaves the library leaves every crate it was in — a dangling
//! membership is never left behind (LIB-006 AC4).

use phairdj_core::{Error, Result, TrackId};
use rusqlite::{params, Connection};

use crate::connect::Library;
use crate::manual_crates::ManualCrate;
use crate::schema::{now_unix_ms, SchemaError, Track, TRACK_COLUMNS};

// ---------------------------------------------------------------------------
// The schema of the crates
// ---------------------------------------------------------------------------

/// Version 6 statements: the tables of the manual crates.
///
/// The tables are additive: a library of an older build keeps every
/// track it already has, and the crates of the user are created empty.
///
/// The membership carries a `position`, so that a crate is an *ordered*
/// collection of tracks and not a mere set.  The position is the number
/// the track had when it was added; a track that is removed leaves a
/// gap, and the order of the rest is untouched.
pub const SCHEMA_V6: &str = r#"
CREATE TABLE IF NOT EXISTS crates (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    created_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS crate_tracks (
    crate_id  INTEGER NOT NULL REFERENCES crates(id) ON DELETE CASCADE,
    track_id  TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    position  INTEGER NOT NULL DEFAULT 0,
    added_at  INTEGER NOT NULL,
    PRIMARY KEY (crate_id, track_id)
);

CREATE INDEX IF NOT EXISTS idx_crate_tracks_track ON crate_tracks(track_id);
"#;

/// Version 6: add the tables of the manual crates.
///
/// The statements are idempotent, so the migration can be applied to a
/// database that already carries the tables.
pub fn apply_v6(conn: &Connection) -> std::result::Result<(), SchemaError> {
    conn.execute_batch(SCHEMA_V6)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// The crates of the library
// ---------------------------------------------------------------------------

impl Library {
    /// Create a manual crate and return its number.
    ///
    /// The name must not be empty: a crate the user cannot name is a
    /// crate the user cannot find again.
    pub fn create_crate(&self, name: &str) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Database(
                "the name of a manual crate must not be empty".to_string(),
            ));
        }

        self.conn
            .execute(
                "INSERT INTO crates (name, created_at) VALUES (?, ?)",
                params![name, now_unix_ms()],
            )
            .map_err(|error| Error::Database(error.to_string()))?;

        Ok(self.conn.last_insert_rowid())
    }

    /// Every manual crate of the library, in the order they were written.
    pub fn list_crates(&self) -> Result<Vec<ManualCrate>> {
        let mut statement = self
            .conn
            .prepare("SELECT id, name, created_at FROM crates ORDER BY id")
            .map_err(|error| Error::Database(error.to_string()))?;

        let rows = statement
            .query_map([], crate_from_row)
            .map_err(|error| Error::Database(error.to_string()))?;

        let mut crates = Vec::new();
        for row in rows {
            crates.push(row.map_err(|error| Error::Database(error.to_string()))?);
        }
        Ok(crates)
    }

    /// One manual crate of the library.
    pub fn get_crate(&self, id: i64) -> Result<ManualCrate> {
        self.conn
            .query_row(
                "SELECT id, name, created_at FROM crates WHERE id = ?",
                params![id],
                crate_from_row,
            )
            .map_err(|error| Error::Database(error.to_string()))
    }

    /// Change the name of a manual crate.
    ///
    /// The answer says whether a crate was changed: a crate that does
    /// not exist is not an error, because the user may have deleted it
    /// in another window.
    pub fn rename_crate(&self, id: i64, name: &str) -> Result<bool> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Database(
                "the name of a manual crate must not be empty".to_string(),
            ));
        }

        let changed = self
            .conn
            .execute("UPDATE crates SET name = ? WHERE id = ?", params![name, id])
            .map_err(|error| Error::Database(error.to_string()))?;

        Ok(changed > 0)
    }

    /// Delete a manual crate.
    ///
    /// The answer says whether a crate was deleted.  The tracks of the
    /// user are never touched by this: only the membership of the crate
    /// goes, and the cascade of the database removes it.
    pub fn delete_crate(&self, id: i64) -> Result<bool> {
        let deleted = self
            .conn
            .execute("DELETE FROM crates WHERE id = ?", params![id])
            .map_err(|error| Error::Database(error.to_string()))?;
        Ok(deleted > 0)
    }

    /// Add a track to a manual crate.
    ///
    /// The answer says whether the track was added.  Adding a track that
    /// is already in the crate changes nothing and is not an error: the
    /// user may click twice, and the crate never holds a track twice.
    pub fn add_track_to_crate(&self, crate_id: i64, track_id: TrackId) -> Result<bool> {
        let track_id = track_id.to_string();
        let position = self.next_position(crate_id)?;

        let added = self
            .conn
            .execute(
                "INSERT OR IGNORE INTO crate_tracks (crate_id, track_id, position, added_at)
                 VALUES (?, ?, ?, ?)",
                params![crate_id, track_id, position, now_unix_ms()],
            )
            .map_err(|error| Error::Database(error.to_string()))?;

        Ok(added > 0)
    }

    /// Remove a track from a manual crate.
    ///
    /// The answer says whether the membership was removed.  A track that
    /// is not in the crate is not an error.
    pub fn remove_track_from_crate(&self, crate_id: i64, track_id: TrackId) -> Result<bool> {
        let removed = self
            .conn
            .execute(
                "DELETE FROM crate_tracks WHERE crate_id = ? AND track_id = ?",
                params![crate_id, track_id.to_string()],
            )
            .map_err(|error| Error::Database(error.to_string()))?;
        Ok(removed > 0)
    }

    /// The tracks of a manual crate, in the order the user put them in.
    pub fn list_crate_tracks(&self, crate_id: i64) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT {TRACK_COLUMNS}
               FROM tracks
               JOIN crate_tracks ON crate_tracks.track_id = tracks.id
              WHERE crate_tracks.crate_id = ?
              ORDER BY crate_tracks.position, crate_tracks.added_at, tracks.id"
        );

        let mut statement = self
            .conn
            .prepare(&sql)
            .map_err(|error| Error::Database(error.to_string()))?;

        let rows = statement
            .query_map(params![crate_id], Track::from_row)
            .map_err(|error| Error::Database(error.to_string()))?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(row.map_err(|error| Error::Database(error.to_string()))?);
        }
        Ok(tracks)
    }

    /// The numbers of the tracks of a manual crate.
    ///
    /// The interface filters the list of the library by a crate; it needs
    /// the numbers of the members only, not the whole rows.
    pub fn list_crate_track_ids(&self, crate_id: i64) -> Result<Vec<TrackId>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT track_id FROM crate_tracks
                  WHERE crate_id = ?
                  ORDER BY position, added_at",
            )
            .map_err(|error| Error::Database(error.to_string()))?;

        let rows = statement
            .query_map(params![crate_id], |row| row.get::<_, String>(0))
            .map_err(|error| Error::Database(error.to_string()))?;

        let mut ids = Vec::new();
        for row in rows {
            let text = row.map_err(|error| Error::Database(error.to_string()))?;
            let id = TrackId::parse(&text).map_err(|error| Error::Database(error.to_string()))?;
            ids.push(id);
        }
        Ok(ids)
    }

    /// The number the next track of a crate gets.
    ///
    /// The position continues after the last one that was used, so that
    /// the order of the tracks the user added stays stable.
    fn next_position(&self, crate_id: i64) -> Result<i64> {
        let highest: Option<i64> = self
            .conn
            .query_row(
                "SELECT MAX(position) FROM crate_tracks WHERE crate_id = ?",
                params![crate_id],
                |row| row.get(0),
            )
            .map_err(|error| Error::Database(error.to_string()))?;

        Ok(highest.map(|value| value + 1).unwrap_or(0))
    }
}

// ---------------------------------------------------------------------------
// The helpers
// ---------------------------------------------------------------------------

/// Read a crate from a row of the query.
fn crate_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ManualCrate> {
    Ok(ManualCrate {
        id: row.get(0)?,
        name: row.get(1)?,
        created_at: row.get(2)?,
    })
}
