// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! connect.rs — Database connection management for the local library.
//!
//! Opens the SQLite file with safe pragmas (WAL mode, foreign keys),
//! applies the numbered schema migrations on every open, and exposes the
//! CRUD helpers used by the rest of the crate.

use std::path::{Path, PathBuf};

use phairdj_core::{Error, Result, TrackId};
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;
use tracing::{debug, info};

use crate::migrations::MIGRATIONS;
use crate::schema::{
    self, AnalysisState, SchemaError, StemsState, Track, CURRENT_VERSION, TRACK_COLUMNS,
};

/// Library-specific errors.  Wrapped into `phairdj_core::Error::Database`.
#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("schema version {found} is newer than supported {supported}")]
    UnsupportedSchema { found: i64, supported: i64 },

    #[error("track not found: {0}")]
    NotFound(TrackId),

    #[error("invalid beatgrid: {detail}")]
    InvalidBeatgrid { detail: String },

    #[error("invalid waveform: {detail}")]
    InvalidWaveform { detail: String },

    #[error("invalid hot cue: {detail}")]
    InvalidHotCue { detail: String },

    #[error(transparent)]
    Schema(#[from] SchemaError),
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
/// `Library` owns one SQLite connection.  Multiple instances may exist;
/// SQLite handles concurrency via WAL.
pub struct Library {
    pub(crate) conn: Connection,
    path: PathBuf,
}

impl Library {
    /// Open or create the library at `path`.
    ///
    /// Applies every pending migration if the schema version is older than
    /// `CURRENT_VERSION`.  A database written by a newer build is refused.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
            // SEC-004: the library holds personal data (paths, titles,
            // artists). The directory and the database file belong to the
            // user alone.
            phairdj_core::config::ensure_private_dir(parent)?;
        }

        let conn = Connection::open(&path).map_err(LibraryError::Sqlite)?;

        // The file exists now; restrict it to the owner.
        phairdj_core::config::ensure_private_file(&path)?;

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

    /// Run the numbered migrations up to `CURRENT_VERSION`.
    ///
    /// Every migration runs in its own transaction together with the
    /// version update, so an interrupted migration leaves the database at
    /// the previous version — never half migrated.
    fn migrate(&mut self) -> Result<()> {
        let current = self.detect_version()?;
        if current > CURRENT_VERSION {
            return Err(LibraryError::UnsupportedSchema {
                found: current,
                supported: CURRENT_VERSION,
            }
            .into());
        }

        for migration in MIGRATIONS.iter().filter(|m| m.version > current) {
            // The library hands out &self, so the transaction is the unchecked
            // variant; the library owns exactly one connection.
            let transaction = self
                .conn
                .unchecked_transaction()
                .map_err(LibraryError::Sqlite)?;
            (migration.apply)(&transaction).map_err(LibraryError::Schema)?;
            set_version(&transaction, migration.version)?;
            transaction.commit().map_err(LibraryError::Sqlite)?;
            debug!(version = migration.version, "migration applied");
        }

        // Normalise the recorded version (a database written by an older
        // build may only carry one of the two version markers).
        // The library hands out &self, so the transaction is the unchecked
        // variant; the library owns exactly one connection.
        let transaction = self
            .conn
            .unchecked_transaction()
            .map_err(LibraryError::Sqlite)?;
        set_version(&transaction, CURRENT_VERSION)?;
        transaction.commit().map_err(LibraryError::Sqlite)?;

        schema::validate(&self.conn).map_err(LibraryError::Schema)?;
        Ok(())
    }

    /// The schema version of the database.
    ///
    /// Both markers are read: `PRAGMA user_version` and the
    /// `schema_version` table.  The higher one wins, so a database that
    /// was written by a newer build is detected even if one marker lagged
    /// behind.
    fn detect_version(&self) -> Result<i64> {
        let user_version: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(LibraryError::Sqlite)?;

        let table_version: i64 = if schema::table_columns(&self.conn, "schema_version")
            .map_err(LibraryError::Schema)?
            .is_empty()
        {
            0
        } else {
            self.conn
                .query_row(
                    "SELECT COALESCE(MAX(version), 0) FROM schema_version",
                    [],
                    |row| row.get(0),
                )
                .map_err(LibraryError::Sqlite)?
        };

        Ok(user_version.max(table_version))
    }

    // ----- CRUD ----------------------------------------------------------

    /// Insert a track row.  Returns the assigned id.
    pub fn insert_track(&self, track: &Track) -> Result<TrackId> {
        insert_track_row(&self.conn, track)
    }

    /// Insert many tracks in one transaction.
    ///
    /// The bulk insert is what the import of a large folder and the
    /// benchmark of the search latency need: one transaction instead of one
    /// per track.
    pub fn insert_tracks(&self, tracks: &[Track]) -> Result<usize> {
        // The library hands out &self, so the transaction is the unchecked
        // variant; the library owns exactly one connection.
        let transaction = self
            .conn
            .unchecked_transaction()
            .map_err(LibraryError::Sqlite)?;
        for track in tracks {
            insert_track_row(&transaction, track)?;
        }
        transaction.commit().map_err(LibraryError::Sqlite)?;
        Ok(tracks.len())
    }

    /// The query plan SQLite uses for a statement.
    ///
    /// PERF-006 asks the measurement to report the plan it used; the
    /// benchmark prints it.
    pub fn explain_query_plan(&self, sql: &str) -> Result<Vec<String>> {
        let mut statement = self
            .conn
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .map_err(LibraryError::Sqlite)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(3))
            .map_err(LibraryError::Sqlite)?;

        let mut plan = Vec::new();
        for row in rows {
            match row {
                Ok(step) => plan.push(step),
                Err(error) => return Err(LibraryError::Sqlite(error).into()),
            }
        }
        Ok(plan)
    }

    /// Fetch one track by id.
    pub fn get_track(&self, id: TrackId) -> Result<Track> {
        let id_s = id.to_string();
        let track = self
            .conn
            .query_row(
                &format!("SELECT {TRACK_COLUMNS} FROM tracks WHERE id = ?"),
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
            .prepare(&format!(
                "SELECT {TRACK_COLUMNS} FROM tracks ORDER BY imported_at DESC, id LIMIT ?"
            ))
            .map_err(LibraryError::Sqlite)?;
        let rows = stmt
            .query_map(params![limit], Track::from_row)
            .map_err(LibraryError::Sqlite)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(LibraryError::Sqlite)?);
        }
        Ok(out)
    }

    /// Update the BPM of a track after the engine detected it.
    ///
    /// The analysis *state* is not touched: the analyser owns the state
    /// machine and reports it through `set_analysis_state`.
    pub fn set_bpm(&self, id: TrackId, bpm: f32) -> Result<()> {
        self.conn
            .execute(
                "UPDATE tracks
                SET bpm = ?,
                    analyzed_at = ?
              WHERE id = ?",
                params![bpm, schema::now_unix_ms(), id.to_string()],
            )
            .map_err(LibraryError::Sqlite)?;
        Ok(())
    }

    /// Store the musical key of a track after the engine detected it.
    ///
    /// The key is stored in the spelling of the engine ("Am", "C", "F#m");
    /// the Camelot wheel of the application reads it later.  The analysis
    /// *state* is not touched: the analyser owns the state machine and
    /// reports it through `set_analysis_state`.
    pub fn set_key(&self, id: TrackId, key: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE tracks
                SET key = ?,
                    analyzed_at = ?
              WHERE id = ?",
                params![key, schema::now_unix_ms(), id.to_string()],
            )
            .map_err(LibraryError::Sqlite)?;
        Ok(())
    }

    /// Store the measured loudness and peak of a track.
    ///
    /// The values are the ones the audio engine measured: the K-weighted
    /// integrated loudness in LUFS and the peak in dBFS.  The analysis
    /// *state* is not touched: the analyser owns the state machine and
    /// reports it through `set_analysis_state`.
    pub fn set_loudness(&self, id: TrackId, loudness_lufs: f32, peak_dbfs: f32) -> Result<()> {
        self.set_loudness_measurement(id, loudness_lufs, peak_dbfs, peak_dbfs)
    }

    /// Store the measured loudness, the sample peak and the true peak.
    ///
    /// The true peak is the peak of the band-limited reconstruction of the
    /// signal; the auto gain uses it to keep the headroom below full
    /// scale.
    pub fn set_loudness_measurement(
        &self,
        id: TrackId,
        loudness_lufs: f32,
        peak_dbfs: f32,
        true_peak_dbfs: f32,
    ) -> Result<()> {
        self.conn
            .execute(
                "UPDATE tracks
                SET loudness_lufs = ?,
                    peak_dbfs = ?,
                    true_peak_dbfs = ?,
                    analyzed_at = ?
              WHERE id = ?",
                params![
                    loudness_lufs,
                    peak_dbfs,
                    true_peak_dbfs,
                    schema::now_unix_ms(),
                    id.to_string()
                ],
            )
            .map_err(LibraryError::Sqlite)?;
        Ok(())
    }

    /// Persist the analysis state of a track.
    ///
    /// `Done` and `Failed` are terminal states and stamp
    /// `analyzed_at`; `Pending` and `Analysing` do not.
    pub fn set_analysis_state(&self, id: TrackId, state: AnalysisState) -> Result<()> {
        self.set_analysis_state_with_reason(id, state, None)
    }

    /// Persist the analysis state of a track together with a reason.
    ///
    /// The reason is stored in the `notes` column, which is where the
    /// library keeps the explanation of a failed analysis.
    pub fn set_analysis_state_with_reason(
        &self,
        id: TrackId,
        state: AnalysisState,
        reason: Option<&str>,
    ) -> Result<()> {
        let analyzed_at = match state {
            AnalysisState::Done | AnalysisState::Failed => Some(schema::now_unix_ms()),
            AnalysisState::Pending | AnalysisState::Analysing => None,
        };
        self.conn
            .execute(
                "UPDATE tracks
                SET analysis_state = ?,
                    analyzed_at = COALESCE(?, analyzed_at),
                    notes = COALESCE(?, notes)
              WHERE id = ?",
                params![state.as_str(), analyzed_at, reason, id.to_string()],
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
            .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))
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
// Version bookkeeping
// ---------------------------------------------------------------------------

/// Record `version` in both version markers.
fn set_version(conn: &Connection, version: i64) -> std::result::Result<(), LibraryError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);
         DELETE FROM schema_version;",
    )
    .map_err(LibraryError::Sqlite)?;
    conn.execute("INSERT INTO schema_version (version) VALUES (?)", [version])
        .map_err(LibraryError::Sqlite)?;
    conn.pragma_update(None, "user_version", version)
        .map_err(LibraryError::Sqlite)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// Insert a track row into an open connection or transaction.
///
/// The same statement serves the single insert and the bulk insert, so the
/// two paths cannot drift apart.
fn insert_track_row(conn: &Connection, track: &Track) -> Result<TrackId> {
    conn.execute(
        "INSERT INTO tracks (
                id, path, rel_path, title, artist, album,
                duration_ms, bpm, key,
                imported_at, analyzed_at,
                analysis_state, stems_state,
                content_hash, file_size_bytes, file_mtime_ms,
                loudness_lufs, peak_dbfs, true_peak_dbfs
            ) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![
            track.id.to_string(),
            track.path,
            track.rel_path,
            track.title,
            track.artist,
            track.album,
            // SQLite stores integers as 64-bit signed values; the domain
            // type is unsigned, so the conversion happens at the boundary of
            // the database.
            track.duration_ms.map(|value| value as i64),
            track.bpm,
            track.key,
            track.imported_at,
            track.analyzed_at,
            track.analysis_state.as_str(),
            track.stems_state.as_str(),
            track.content_hash,
            track.file_size_bytes.map(|value| value as i64),
            track.file_mtime_ms,
            track.loudness_lufs,
            track.peak_dbfs,
            track.true_peak_dbfs,
        ],
    )
    .map_err(LibraryError::Sqlite)?;
    Ok(track.id)
}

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
    fn open_records_the_current_schema_version() {
        let lib = open_temp();
        let version: i64 = lib
            .conn()
            .query_row("SELECT version FROM schema_version", [], |r| r.get(0))
            .expect("schema version");
        assert_eq!(version, CURRENT_VERSION);
        let user_version: i64 = lib
            .conn()
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("user version");
        assert_eq!(user_version, CURRENT_VERSION);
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
}
