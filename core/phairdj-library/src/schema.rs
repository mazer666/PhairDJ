// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! schema.rs — SQLite schema, versioned migrations and Rust models.
//!
//! The schema is versioned.  Every migration is numbered and applied in
//! ascending order; `PRAGMA user_version` and the `schema_version` table
//! always carry the same number.  A database written by a newer build is
//! refused instead of being opened with an unknown layout.

use phairdj_core::TrackId;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors raised while preparing or applying the schema.
#[derive(Debug, Error)]
pub enum SchemaError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("library schema error: {detail}")]
    Incompatible { detail: String },
}

// ---------------------------------------------------------------------------
// Schema SQL
// ---------------------------------------------------------------------------

/// Baseline schema (version 1): the tables every library needs.
pub const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS schema_version (
    version INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS tracks (
    id              TEXT PRIMARY KEY,
    path            TEXT NOT NULL UNIQUE,
    rel_path        TEXT,
    title           TEXT,
    artist          TEXT,
    album           TEXT,
    isrc            TEXT,
    duration_ms     INTEGER,
    sample_rate     INTEGER,
    channels        INTEGER,
    bitrate_kbps    INTEGER,
    bpm             REAL,
    key             TEXT,
    energy          REAL,
    first_beat_ms   INTEGER,
    imported_at     INTEGER NOT NULL,
    analyzed_at     INTEGER,
    analysis_state  TEXT NOT NULL DEFAULT 'pending',
    stems_state     TEXT NOT NULL DEFAULT 'pending',
    lyrics_state    TEXT NOT NULL DEFAULT 'pending',
    notes           TEXT
);
"#;

/// Indexes of the `tracks` table, applied after the columns exist.
///
/// They are separate from the table definitions because a database of an
/// older build may carry a `tracks` table without the indexed columns;
/// the columns are added first, the indexes afterwards.
pub const SCHEMA_V1_INDEXES: &str = r#"
CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
CREATE INDEX IF NOT EXISTS idx_tracks_bpm    ON tracks(bpm);
CREATE INDEX IF NOT EXISTS idx_tracks_key    ON tracks(key);
"#;

/// Version 2 statements: the index over the content hash.
pub const SCHEMA_V2: &str = r#"
CREATE INDEX IF NOT EXISTS idx_tracks_content_hash ON tracks(content_hash);
"#;

/// Version 3 statements: the beatgrid table.
///
/// The beatgrid is stored apart from the `tracks` row because it has its
/// own life cycle: it is invalidated when the file content changes, and it
/// can be replaced by a manual override without touching the rest of the
/// analysis.  The foreign key ties every beatgrid to a track and removes
/// it together with the track.
pub const SCHEMA_V3: &str = r#"
CREATE TABLE IF NOT EXISTS beatgrids (
    track_id           TEXT PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    bpm                REAL NOT NULL,
    first_beat_frame   INTEGER NOT NULL,
    sample_rate        INTEGER NOT NULL,
    reliable           INTEGER NOT NULL,
    manual_override    INTEGER NOT NULL DEFAULT 0,
    content_hash       TEXT NOT NULL,
    updated_at         INTEGER NOT NULL
);
"#;

/// Version 4 statements: the loudness columns of the `tracks` table.
///
/// The columns are nullable: `NULL` means that the track was not measured
/// yet.  The migration adds them to an existing table, so a library of an
/// older build keeps every row it already has.
pub const SCHEMA_V4: &str = r#"
ALTER TABLE tracks ADD COLUMN loudness_lufs REAL;
ALTER TABLE tracks ADD COLUMN peak_dbfs     REAL;
ALTER TABLE tracks ADD COLUMN true_peak_dbfs REAL;
"#;

/// Schema version this build of `phairdj-library` writes and reads.
pub const CURRENT_VERSION: i64 = 4;

/// Columns selected for a `Track`, in the order `Track::from_row` expects.
pub const TRACK_COLUMNS: &str = "id, path, rel_path, title, artist, album,      duration_ms, bpm, key, imported_at, analyzed_at, analysis_state, stems_state,      content_hash, file_size_bytes, file_mtime_ms, notes,      loudness_lufs, peak_dbfs, true_peak_dbfs";

/// Columns of the `tracks` table that version 1 owns.
const V1_TRACK_COLUMNS: &[(&str, &str)] = &[
    ("rel_path", "TEXT"),
    ("title", "TEXT"),
    ("artist", "TEXT"),
    ("album", "TEXT"),
    ("isrc", "TEXT"),
    ("duration_ms", "INTEGER"),
    ("sample_rate", "INTEGER"),
    ("channels", "INTEGER"),
    ("bitrate_kbps", "INTEGER"),
    ("bpm", "REAL"),
    ("key", "TEXT"),
    ("energy", "REAL"),
    ("first_beat_ms", "INTEGER"),
    ("imported_at", "INTEGER NOT NULL DEFAULT 0"),
    ("analyzed_at", "INTEGER"),
    ("analysis_state", "TEXT NOT NULL DEFAULT 'pending'"),
    ("stems_state", "TEXT NOT NULL DEFAULT 'pending'"),
    ("lyrics_state", "TEXT NOT NULL DEFAULT 'pending'"),
    ("notes", "TEXT"),
];

/// Columns of the `tracks` table that version 2 owns.
const V2_TRACK_COLUMNS: &[(&str, &str)] = &[
    ("content_hash", "TEXT"),
    ("file_size_bytes", "INTEGER"),
    ("file_mtime_ms", "INTEGER"),
];

/// Columns of the `tracks` table that version 4 owns.
const V4_TRACK_COLUMNS: &[(&str, &str)] = &[
    ("loudness_lufs", "REAL"),
    ("peak_dbfs", "REAL"),
    ("true_peak_dbfs", "REAL"),
];

/// Columns without which the `tracks` table cannot be used at all.
const REQUIRED_TRACK_COLUMNS: &[&str] = &["id", "path"];

// ---------------------------------------------------------------------------
// Migrations
// ---------------------------------------------------------------------------

/// One numbered migration step.
pub struct Migration {
    /// Schema version this step produces.
    pub version: i64,
    /// Human readable description, used in the log.
    pub description: &'static str,
    /// The step itself.
    pub apply: fn(&Connection) -> Result<(), SchemaError>,
}

/// All migrations, in ascending order.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        description: "baseline tables",
        apply: apply_v1,
    },
    Migration {
        version: 2,
        description: "content hash columns for duplicate detection",
        apply: apply_v2,
    },
    Migration {
        version: 3,
        description: "beatgrid table with manual override and cache invalidation",
        apply: apply_v3,
    },
    Migration {
        version: 4,
        description: "loudness and peak columns for the auto gain",
        apply: apply_v4,
    },
];

/// Version 1: create the baseline tables and complete a legacy table.
///
/// Public so that a test can build a database of an earlier version
/// without repeating the column definitions.
pub fn apply_v1(conn: &Connection) -> Result<(), SchemaError> {
    conn.execute_batch(SCHEMA_V1)?;
    // The columns come before the indexes: a table of an older build may
    // not have the indexed columns yet.
    ensure_columns(conn, V1_TRACK_COLUMNS)?;
    conn.execute_batch(SCHEMA_V1_INDEXES)?;
    Ok(())
}

/// Version 2: add the content hash columns and their index.
///
/// Public for the same reason as `apply_v1`.
pub fn apply_v2(conn: &Connection) -> Result<(), SchemaError> {
    ensure_columns(conn, V2_TRACK_COLUMNS)?;
    conn.execute_batch(SCHEMA_V2)?;
    Ok(())
}

/// Version 3: add the beatgrid table.
///
/// The statement is idempotent, so the migration can be applied to a
/// database that already carries the table.
fn apply_v3(conn: &Connection) -> Result<(), SchemaError> {
    conn.execute_batch(SCHEMA_V3)?;
    Ok(())
}

/// Version 4: add the loudness columns.
///
/// The columns are added one by one, so the migration is idempotent: a
/// database that already carries them is left alone.  The rows of an
/// existing library keep their values; the new columns stay `NULL` until
/// a track is measured.
fn apply_v4(conn: &Connection) -> Result<(), SchemaError> {
    ensure_columns(conn, V4_TRACK_COLUMNS)?;
    Ok(())
}

/// Add every column of `columns` that the `tracks` table does not have yet.
///
/// This keeps the migration applicable to databases written by an older
/// build, whose `tracks` table may miss columns that the current code
/// expects.  `ALTER TABLE ADD COLUMN` is not available with an
/// `IF NOT EXISTS` clause in SQLite, hence the explicit check.
pub fn ensure_columns(conn: &Connection, columns: &[(&str, &str)]) -> Result<(), SchemaError> {
    let existing = table_columns(conn, "tracks")?;
    for (name, clause) in columns {
        if !existing.iter().any(|column| column == name) {
            conn.execute_batch(&format!("ALTER TABLE tracks ADD COLUMN {name} {clause}"))?;
        }
    }
    Ok(())
}

/// Names of the columns of `table`.
pub fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, SchemaError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
    let mut names = Vec::new();
    for row in rows {
        names.push(row?);
    }
    Ok(names)
}

/// Check that the `tracks` table has the columns the library needs.
///
/// A database that carries a `tracks` table without `id` or `path` is
/// not usable; opening it must fail with a diagnosable error instead of
/// panicking later on.
pub fn validate(conn: &Connection) -> Result<(), SchemaError> {
    let existing = table_columns(conn, "tracks")?;
    if existing.is_empty() {
        return Err(SchemaError::Incompatible {
            detail: "the tracks table is missing".to_string(),
        });
    }
    let missing: Vec<&str> = REQUIRED_TRACK_COLUMNS
        .iter()
        .copied()
        .filter(|column| !existing.iter().any(|name| name == column))
        .collect();
    if !missing.is_empty() {
        return Err(SchemaError::Incompatible {
            detail: format!(
                "the tracks table is missing the column(s) {}",
                missing.join(", ")
            ),
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Rust models
// ---------------------------------------------------------------------------

/// Analysis state of a track.
///
/// The vocabulary is the one the desktop shell works with:
/// `pending` → `analysing` → `done`, with `failed` as the terminal
/// error state.  Legacy values written by earlier builds (`raw`,
/// `beatgrid`, `full`) are still understood when reading a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnalysisState {
    /// Imported, no analysis run yet.
    Pending,
    /// The analyser is working on this track.
    Analysing,
    /// All analysis fields are populated.
    Done,
    /// Analysis failed; the reason is stored in the `notes` column.
    Failed,
}

impl AnalysisState {
    /// The value stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            AnalysisState::Pending => "pending",
            AnalysisState::Analysing => "analysing",
            AnalysisState::Done => "done",
            AnalysisState::Failed => "failed",
        }
    }

    /// Parse a stored value.  Unknown values fall back to `Pending`.
    pub fn parse(value: &str) -> Self {
        match value {
            "analysing" | "beatgrid" => AnalysisState::Analysing,
            "done" | "full" => AnalysisState::Done,
            "failed" => AnalysisState::Failed,
            _ => AnalysisState::Pending,
        }
    }
}

/// State of the stem-separation cache for a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StemsState {
    Pending,
    Running,
    Cached,
    Failed,
}

impl StemsState {
    /// The value stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            StemsState::Pending => "pending",
            StemsState::Running => "running",
            StemsState::Cached => "cached",
            StemsState::Failed => "failed",
        }
    }

    /// Parse a stored value.  Unknown values fall back to `Pending`.
    pub fn parse(value: &str) -> Self {
        match value {
            "running" => StemsState::Running,
            "cached" => StemsState::Cached,
            "failed" => StemsState::Failed,
            _ => StemsState::Pending,
        }
    }
}

/// One row in the `tracks` table.  Optional fields mirror SQL nullability.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub path: String,
    pub rel_path: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub bpm: Option<f32>,
    pub key: Option<String>,
    pub imported_at: i64,
    pub analyzed_at: Option<i64>,
    pub analysis_state: AnalysisState,
    pub stems_state: StemsState,
    /// SHA-256 of the file content — the duplicate key.
    pub content_hash: Option<String>,
    /// Size of the file in bytes at import time.
    pub file_size_bytes: Option<u64>,
    /// Modification time of the file in unix milliseconds at import time.
    pub file_mtime_ms: Option<i64>,
    /// Free-text note, e.g. the reason of a failed analysis.
    pub notes: Option<String>,
    /// K-weighted integrated loudness in LUFS (ITU-R BS.1770-4).
    ///
    /// `None` when the track was not measured yet.
    pub loudness_lufs: Option<f32>,
    /// Sample peak in dBFS.
    ///
    /// `None` when the track was not measured yet.
    pub peak_dbfs: Option<f32>,
    /// True peak in dBFS (four times oversampled).
    ///
    /// `None` when the track was not measured yet.
    pub true_peak_dbfs: Option<f32>,
}

impl Track {
    /// Build a minimal track for a freshly imported file.
    pub fn new_from_path(path: impl Into<String>) -> Self {
        Self {
            id: TrackId::new(),
            path: path.into(),
            rel_path: None,
            title: None,
            artist: None,
            album: None,
            duration_ms: None,
            bpm: None,
            key: None,
            imported_at: now_unix_ms(),
            analyzed_at: None,
            analysis_state: AnalysisState::Pending,
            stems_state: StemsState::Pending,
            content_hash: None,
            file_size_bytes: None,
            file_mtime_ms: None,
            notes: None,
            loudness_lufs: None,
            peak_dbfs: None,
            true_peak_dbfs: None,
        }
    }

    /// Map a rusqlite row to a track.
    ///
    /// The SELECT must list the columns in the order of `TRACK_COLUMNS`.
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        let id_s: String = row.get(0)?;
        let id = TrackId::parse(&id_s).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })?;
        Ok(Track {
            id,
            path: row.get(1)?,
            rel_path: row.get(2)?,
            title: row.get(3)?,
            artist: row.get(4)?,
            album: row.get(5)?,
            duration_ms: row.get::<_, Option<i64>>(6)?.map(|value| value as u64),
            bpm: row.get(7)?,
            key: row.get(8)?,
            imported_at: row.get(9)?,
            analyzed_at: row.get(10)?,
            analysis_state: AnalysisState::parse(&row.get::<_, String>(11)?),
            stems_state: StemsState::parse(&row.get::<_, String>(12)?),
            content_hash: row.get(13)?,
            file_size_bytes: row.get::<_, Option<i64>>(14)?.map(|value| value as u64),
            file_mtime_ms: row.get(15)?,
            notes: row.get(16)?,
            loudness_lufs: row.get(17)?,
            peak_dbfs: row.get(18)?,
            true_peak_dbfs: row.get(19)?,
        })
    }
}

/// Current unix time in milliseconds.
pub fn now_unix_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_analysis_state_round_trips_through_its_string_form() {
        for state in [
            AnalysisState::Pending,
            AnalysisState::Analysing,
            AnalysisState::Done,
            AnalysisState::Failed,
        ] {
            assert_eq!(AnalysisState::parse(state.as_str()), state);
        }
    }

    #[test]
    fn legacy_analysis_states_are_still_understood() {
        assert_eq!(AnalysisState::parse("raw"), AnalysisState::Pending);
        assert_eq!(AnalysisState::parse("beatgrid"), AnalysisState::Analysing);
        assert_eq!(AnalysisState::parse("full"), AnalysisState::Done);
    }

    #[test]
    fn an_unknown_analysis_state_falls_back_to_pending() {
        assert_eq!(AnalysisState::parse("nonsense"), AnalysisState::Pending);
        assert_eq!(AnalysisState::parse(""), AnalysisState::Pending);
    }

    #[test]
    fn the_stems_state_round_trips_through_its_string_form() {
        for state in [
            StemsState::Pending,
            StemsState::Running,
            StemsState::Cached,
            StemsState::Failed,
        ] {
            assert_eq!(StemsState::parse(state.as_str()), state);
        }
    }

    #[test]
    fn an_unknown_stems_state_falls_back_to_pending() {
        assert_eq!(StemsState::parse("nonsense"), StemsState::Pending);
        assert_eq!(StemsState::parse(""), StemsState::Pending);
    }

    #[test]
    fn a_new_track_starts_in_the_pending_state() {
        let track = Track::new_from_path("/music/song.flac");
        assert_eq!(track.path, "/music/song.flac");
        assert_eq!(track.analysis_state, AnalysisState::Pending);
        assert_eq!(track.stems_state, StemsState::Pending);
        assert!(track.bpm.is_none());
        assert!(track.analyzed_at.is_none());
        assert!(track.content_hash.is_none());
        assert!(track.loudness_lufs.is_none());
        assert!(track.peak_dbfs.is_none());
        assert!(track.true_peak_dbfs.is_none());
    }

    #[test]
    fn a_new_track_carries_an_import_timestamp() {
        let before = now_unix_ms();
        let track = Track::new_from_path("/music/song.flac");
        assert!(track.imported_at >= before);
        assert!(track.imported_at > 1_577_836_800_000);
    }

    #[test]
    fn the_current_version_is_the_newest_migration() {
        let newest = MIGRATIONS
            .iter()
            .map(|m| m.version)
            .max()
            .expect("migrations");
        assert_eq!(CURRENT_VERSION, newest);
    }

    #[test]
    fn the_migrations_are_numbered_in_ascending_order() {
        let mut previous = 0;
        for migration in MIGRATIONS {
            assert!(migration.version > previous, "migrations must ascend");
            previous = migration.version;
        }
    }

    #[test]
    fn the_v1_schema_creates_the_expected_tables() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let path = dir.path().join("library.db");
        let conn = Connection::open(&path).expect("open");
        conn.execute_batch(SCHEMA_V1).expect("apply schema");

        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .expect("prepare")
            .query_map([], |row| row.get(0))
            .expect("query")
            .collect::<rusqlite::Result<Vec<String>>>()
            .expect("rows");
        assert!(tables.contains(&"schema_version".to_string()));
        assert!(tables.contains(&"tracks".to_string()));
    }

    #[test]
    fn validate_rejects_a_table_without_the_required_columns() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let conn = Connection::open(dir.path().join("library.db")).expect("open");
        conn.execute_batch("CREATE TABLE tracks (id TEXT PRIMARY KEY);")
            .expect("create");
        let err = validate(&conn).expect_err("must fail");
        assert!(
            err.to_string().contains("missing the column(s) path"),
            "unexpected error: {err}"
        );
    }
}
