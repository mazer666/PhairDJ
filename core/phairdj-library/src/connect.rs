// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! connect.rs — Database connection management for the local library.
//!
//! Opens the SQLite file with safe pragmas (WAL mode, foreign keys),
//! applies schema migrations on first open, and exposes a small set of
//! CRUD helpers used by the rest of the crate.

use std::path::{Path, PathBuf};

use phairdj_core::{Error, Result, TrackId};
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;
use tracing::{debug, info};

use crate::schema::{self, AnalysisState, StemsState, Track, CURRENT_VERSION, SCHEMA_V1};

/// Library-specific errors.  Wrapped into `phairdj_core::Error::Database`.
#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("schema version {found} is newer than supported {supported}")]
    UnsupportedSchema { found: i64, supported: i64 },

    #[error("track not found: {0}")]
    NotFound(TrackId),
}

impl From<LibraryError> for Error {
    fn from(e: LibraryError) -> Self {
        Error::Database(e.to_string())
    }
}

// ---------------------------------------------------------------------------
// Library handle
// ---------------------------------------------------------------------------

/// A handle to the local music library.
///
/// `Library` owns one SQLite connection.  Multiple instances may exist; SQLite
/// handles concurrency via WAL.  For Phase 1 a single connection is enough;
/// a connection pool can be added later if needed.
pub struct Library {
    conn: Connection,
    path: PathBuf,
}

impl Library {
    /// Open or create the library at `path`.
    ///
    /// Applies pending migrations if the schema version is older than
    /// `CURRENT_VERSION`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(&path).map_err(LibraryError::Sqlite)?;

        // Recommended pragmas for a desktop app.
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(LibraryError::Sqlite)?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(LibraryError::Sqlite)?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(LibraryError::Sqlite)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(LibraryError::Sqlite)?;

        let mut lib = Self { conn, path };
        lib.migrate()?;
        info!(path = ?lib.path, "library opened");
        Ok(lib)
    }

    /// Run schema migrations up to `CURRENT_VERSION`.
    fn migrate(&mut self) -> Result<()> {
        // Always create v1 baseline if missing (idempotent).
        self.conn
            .execute_batch(SCHEMA_V1)
            .map_err(LibraryError::Sqlite)?;

        // Read the current schema version.
        let v: Option<i64> = self
            .conn
            .query_row("SELECT version FROM schema_version", [], |r| r.get(0))
            .optional()
            .map_err(LibraryError::Sqlite)?;

        match v {
            None => {
                // First run — record version.
                self.conn
                    .execute(
                        "INSERT INTO schema_version (version) VALUES (?)",
                        params![CURRENT_VERSION],
                    )
                    .map_err(LibraryError::Sqlite)?;
            }
            Some(v) if v > CURRENT_VERSION => {
                return Err(LibraryError::UnsupportedSchema {
                    found: v,
                    supported: CURRENT_VERSION,
                }
                .into());
            }
            Some(_) => {
                // Future migrations will go here.  Phase 1 has only v1.
                debug!(version = v, "schema is up to date");
            }
        }
        Ok(())
    }

    // ----- CRUD ----------------------------------------------------------

    /// Insert a track row.  Returns the assigned id.
    pub fn insert_track(&self, track: &Track) -> Result<TrackId> {
        self.conn
            .execute(
                "INSERT INTO tracks (
                id, path, rel_path, title, artist, album,
                duration_ms, bpm, key,
                imported_at, analyzed_at,
                analysis_state, stems_state
            ) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
                params![
                    track.id.to_string(),
                    track.path,
                    track.rel_path,
                    track.title,
                    track.artist,
                    track.album,
                    // SQLite stores integers as 64-bit signed values; the
                    // domain type is unsigned, so the conversion happens at
                    // the boundary of the database.
                    track.duration_ms.map(|value| value as i64),
                    track.bpm,
                    track.key,
                    track.imported_at,
                    track.analyzed_at,
                    track.analysis_state.as_str(),
                    track.stems_state.as_str(),
                ],
            )
            .map_err(LibraryError::Sqlite)?;
        Ok(track.id)
    }

    /// Fetch one track by id.
    pub fn get_track(&self, id: TrackId) -> Result<Track> {
        let id_s = id.to_string();
        let track = self
            .conn
            .query_row(
                "SELECT id, path, rel_path, title, artist, album,
                    duration_ms, bpm, key,
                    imported_at, analyzed_at,
                    analysis_state, stems_state
             FROM tracks WHERE id = ?",
                params![id_s],
                Track::from_row,
            )
            .optional()
            .map_err(LibraryError::Sqlite)?
            .ok_or_else(|| Error::Database(format!("track not found: {id}")))?;
        Ok(track)
    }

    /// List the most recent N tracks.
    pub fn recent(&self, limit: u32) -> Result<Vec<Track>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, path, rel_path, title, artist, album,
                    duration_ms, bpm, key,
                    imported_at, analyzed_at,
                    analysis_state, stems_state
             FROM tracks ORDER BY imported_at DESC LIMIT ?",
            )
            .map_err(LibraryError::Sqlite)?;
        let rows = stmt
            .query_map(params![limit], Track::from_row)
            .map_err(LibraryError::Sqlite)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(LibraryError::Sqlite)?);
        }
        Ok(out)
    }

    /// Update analysis fields after the engine has finished BPM detection.
    pub fn set_bpm(&self, id: TrackId, bpm: f32) -> Result<()> {
        self.conn
            .execute(
                "UPDATE tracks
                SET bpm = ?,
                    analysis_state = ?,
                    analyzed_at = ?
              WHERE id = ?",
                params![
                    bpm,
                    AnalysisState::Beatgrid.as_str(),
                    schema::now_unix_ms(),
                    id.to_string(),
                ],
            )
            .map_err(LibraryError::Sqlite)?;
        Ok(())
    }

    /// Update stems-cache state after the analyser finishes.
    pub fn set_stems_state(&self, id: TrackId, state: StemsState) -> Result<()> {
        self.conn
            .execute(
                "UPDATE tracks SET stems_state = ? WHERE id = ?",
                params![state.as_str(), id.to_string()],
            )
            .map_err(LibraryError::Sqlite)?;
        Ok(())
    }

    /// Delete a track from the library (does not remove the audio file).
    pub fn delete(&self, id: TrackId) -> Result<()> {
        self.conn
            .execute("DELETE FROM tracks WHERE id = ?", params![id.to_string()])
            .map_err(LibraryError::Sqlite)?;
        Ok(())
    }

    /// Total track count.
    pub fn count(&self) -> Result<i64> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))
            .map_err(LibraryError::Sqlite)?;
        Ok(n)
    }

    /// Path the library was opened from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Borrow the underlying connection (used by sibling modules).
    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn open_temp() -> Library {
        let dir = tempfile::tempdir().unwrap();
        Library::open(dir.path().join("library.db")).unwrap()
    }

    /// Open the library and return the error instead of the handle.
    fn open_error(path: &std::path::Path) -> Error {
        match Library::open(path) {
            Ok(_) => panic!("opening {path:?} must fail"),
            Err(err) => err,
        }
    }

    #[test]
    fn open_and_count_zero() {
        let lib = open_temp();
        assert_eq!(lib.count().unwrap(), 0);
    }

    #[test]
    fn insert_and_get_roundtrip() {
        let lib = open_temp();
        let mut t = Track::new_from_path("/music/song.flac");
        t.title = Some("Test Track".into());
        t.artist = Some("Test Artist".into());
        let id = lib.insert_track(&t).unwrap();
        let got = lib.get_track(id).unwrap();
        assert_eq!(got.title.as_deref(), Some("Test Track"));
        assert_eq!(got.artist.as_deref(), Some("Test Artist"));
        assert_eq!(lib.count().unwrap(), 1);
    }

    #[test]
    fn set_bpm_updates_state() {
        let lib = open_temp();
        let t = Track::new_from_path("/music/song.flac");
        let id = lib.insert_track(&t).unwrap();
        lib.set_bpm(id, 128.5).unwrap();
        let got = lib.get_track(id).unwrap();
        assert!(got.bpm.is_some());
        assert!((got.bpm.unwrap() - 128.5).abs() < 0.01);
        assert_eq!(got.analysis_state, AnalysisState::Beatgrid);
    }

    #[test]
    fn delete_removes_track() {
        let lib = open_temp();
        let t = Track::new_from_path("/music/song.flac");
        let id = lib.insert_track(&t).unwrap();
        lib.delete(id).unwrap();
        assert_eq!(lib.count().unwrap(), 0);
    }

    #[test]
    fn open_records_the_current_schema_version() {
        let lib = open_temp();
        let version: i64 = lib
            .conn()
            .query_row("SELECT version FROM schema_version", [], |r| r.get(0))
            .expect("schema version");
        assert_eq!(version, CURRENT_VERSION);
    }

    #[test]
    fn reopening_the_same_database_keeps_the_schema_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        {
            let lib = Library::open(&path).unwrap();
            lib.insert_track(&Track::new_from_path("/music/song.flac"))
                .unwrap();
        }
        // The migration is idempotent: a second open must not fail and must
        // not duplicate the version row.
        let lib = Library::open(&path).expect("reopen");
        let version: i64 = lib
            .conn()
            .query_row("SELECT version FROM schema_version", [], |r| r.get(0))
            .expect("schema version");
        assert_eq!(version, CURRENT_VERSION);
        assert_eq!(lib.count().unwrap(), 1);
    }

    #[test]
    fn open_rejects_a_database_written_by_a_newer_build() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        {
            let lib = Library::open(&path).unwrap();
            lib.conn()
                .execute(
                    "UPDATE schema_version SET version = ?",
                    params![CURRENT_VERSION + 1],
                )
                .unwrap();
        }
        let err = open_error(&path);
        let message = err.to_string();
        assert!(
            message.contains("newer than supported"),
            "unexpected error: {message}"
        );
    }

    #[test]
    fn open_rejects_a_corrupted_database_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        std::fs::write(&path, b"this is definitely not a sqlite database").unwrap();
        // The library must report an error instead of panicking.
        let err = open_error(&path);
        assert!(matches!(err, Error::Database(_)), "unexpected error: {err}");
    }

    #[test]
    fn open_rejects_a_path_below_a_regular_file() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let err = open_error(&blocker.join("library.db"));
        assert!(matches!(err, Error::Io(_)), "unexpected error: {err}");
    }

    #[test]
    fn insert_returns_the_id_of_the_stored_track() {
        let lib = open_temp();
        let mut track = Track::new_from_path("/music/song.flac");
        let expected = track.id;
        let id = lib.insert_track(&track).unwrap();
        assert_eq!(id, expected);
        track.title = Some("Ignored".into());
        assert_eq!(lib.get_track(id).unwrap().title, None);
    }

    #[test]
    fn insert_rejects_a_duplicate_path() {
        let lib = open_temp();
        lib.insert_track(&Track::new_from_path("/music/song.flac"))
            .unwrap();
        let err = lib
            .insert_track(&Track::new_from_path("/music/song.flac"))
            .expect_err("the path column is unique");
        assert!(matches!(err, Error::Database(_)), "unexpected error: {err}");
        assert_eq!(lib.count().unwrap(), 1);
    }

    #[test]
    fn get_track_reports_a_missing_id() {
        let lib = open_temp();
        let err = lib.get_track(TrackId::new()).expect_err("unknown id");
        let message = err.to_string();
        assert!(
            message.contains("track not found"),
            "unexpected error: {message}"
        );
    }

    #[test]
    fn recent_returns_the_newest_tracks_first() {
        let lib = open_temp();
        for (index, name) in ["oldest.flac", "middle.flac", "newest.flac"]
            .iter()
            .enumerate()
        {
            let mut track = Track::new_from_path(format!("/music/{name}"));
            track.imported_at = 1_000 + index as i64;
            lib.insert_track(&track).unwrap();
        }
        let recent = lib.recent(3).unwrap();
        assert_eq!(recent.len(), 3);
        assert_eq!(recent[0].path, "/music/newest.flac");
        assert_eq!(recent[1].path, "/music/middle.flac");
        assert_eq!(recent[2].path, "/music/oldest.flac");
    }

    #[test]
    fn recent_respects_the_limit() {
        let lib = open_temp();
        for index in 0..5 {
            let mut track = Track::new_from_path(format!("/music/{index}.flac"));
            track.imported_at = 1_000 + index;
            lib.insert_track(&track).unwrap();
        }
        assert_eq!(lib.recent(2).unwrap().len(), 2);
        assert_eq!(lib.recent(0).unwrap().len(), 0);
    }

    #[test]
    fn deleting_an_unknown_track_keeps_the_count() {
        let lib = open_temp();
        lib.insert_track(&Track::new_from_path("/music/song.flac"))
            .unwrap();
        lib.delete(TrackId::new()).expect("delete of an unknown id");
        assert_eq!(lib.count().unwrap(), 1);
    }

    #[test]
    fn set_stems_state_is_persisted() {
        let lib = open_temp();
        let id = lib
            .insert_track(&Track::new_from_path("/music/song.flac"))
            .unwrap();
        lib.set_stems_state(id, StemsState::Cached).unwrap();
        assert_eq!(lib.get_track(id).unwrap().stems_state, StemsState::Cached);
        lib.set_stems_state(id, StemsState::Failed).unwrap();
        assert_eq!(lib.get_track(id).unwrap().stems_state, StemsState::Failed);
    }

    #[test]
    fn the_library_remembers_the_path_it_was_opened_from() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let lib = Library::open(&path).unwrap();
        assert_eq!(lib.path(), path.as_path());
    }
}
