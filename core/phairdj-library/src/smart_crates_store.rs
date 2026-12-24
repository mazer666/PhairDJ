// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! smart_crates_store.rs — the smart crates in the database.
//!
//! The module owns the table of the crates, the migration that writes
//! it and every statement that reads or writes a crate.
//!
//! The numeric and the text rules are evaluated by SQLite; the rule
//! about the key needs the Camelot wheel and is applied by the library
//! on the rows the database returned.  A test proves that both ways
//! name the same tracks, so the crate of the interface and the crate of
//! the database can never drift apart.

use phairdj_core::{Error, Result};
use rusqlite::types::Value;
use rusqlite::{params, Connection, OptionalExtension};

use crate::connect::Library;
use crate::schema::{now_unix_ms, SchemaError, Track, TRACK_COLUMNS};
use crate::smart_crates::{SmartCrate, SmartCrateFilter};

// ---------------------------------------------------------------------------
// The schema of the crates
// ---------------------------------------------------------------------------

/// Version 5 statements: the table of the smart crates.
///
/// The table is additive: a library of an older build keeps every track
/// it already has.  The rules of a crate are columns of the row, so a
/// crate is read without parsing a text document.
///
/// The `library_meta` table carries the marks of the library itself; the
/// crate that was seeded once is one of them.
pub const SCHEMA_V5: &str = r#"
CREATE TABLE IF NOT EXISTS smart_crates (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    name              TEXT NOT NULL,
    bpm_min           REAL,
    bpm_max           REAL,
    key_query         TEXT,
    text_query        TEXT,
    loudness_min_lufs REAL,
    loudness_max_lufs REAL,
    is_default        INTEGER NOT NULL DEFAULT 0,
    created_at        INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS library_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

/// The mark that says that the shipped crates were written already.
const SEED_MARK: &str = "smart_crates_seeded";

/// The crates that ship with the application.
///
/// The three crates are a starting point for the DJ: the warm-up before
/// the peak, the peak itself and the tracks that carry the floor.
pub fn shipped_smart_crates() -> Vec<(&'static str, SmartCrateFilter)> {
    vec![
        (
            "Warm-Up (95-118 BPM)",
            SmartCrateFilter {
                bpm_min: Some(95.0),
                bpm_max: Some(118.0),
                ..SmartCrateFilter::empty()
            },
        ),
        (
            "Peak Time (122-132 BPM)",
            SmartCrateFilter {
                bpm_min: Some(122.0),
                bpm_max: Some(132.0),
                ..SmartCrateFilter::empty()
            },
        ),
        (
            "High Energy (132+ BPM)",
            SmartCrateFilter {
                bpm_min: Some(132.0),
                ..SmartCrateFilter::empty()
            },
        ),
    ]
}

/// Version 5: add the table of the smart crates and write the shipped crates.
///
/// The statements are idempotent, so the migration can be applied to a
/// database that already carries the table.
///
/// The shipped crates are written once.  The mark in `library_meta`
/// remembers that they were written, so a user who deletes them does
/// not find them again at the next start of the application.
pub fn apply_v5(conn: &Connection) -> std::result::Result<(), SchemaError> {
    conn.execute_batch(SCHEMA_V5)?;

    let seeded: Option<String> = conn
        .query_row(
            "SELECT value FROM library_meta WHERE key = ?",
            params![SEED_MARK],
            |row| row.get(0),
        )
        .optional()?;

    if seeded.is_some() {
        return Ok(());
    }

    let now = now_unix_ms();
    for (name, filter) in shipped_smart_crates() {
        insert_crate(conn, name, &filter, true, now)?;
    }

    conn.execute(
        "INSERT OR REPLACE INTO library_meta (key, value) VALUES (?, ?)",
        params![SEED_MARK, now.to_string()],
    )?;

    Ok(())
}

// ---------------------------------------------------------------------------
// The crates of the library
// ---------------------------------------------------------------------------

impl Library {
    /// Save a new smart crate and return its number.
    ///
    /// The name must not be empty: a crate the user cannot name is a
    /// crate the user cannot find again.
    pub fn save_smart_crate(&self, name: &str, filter: &SmartCrateFilter) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Database(
                "the name of a smart crate must not be empty".to_string(),
            ));
        }

        let conn = self.conn();
        insert_crate(conn, name, filter, false, now_unix_ms())
            .map_err(|error| Error::Database(error.to_string()))
    }

    /// Change the name and the rules of a smart crate.
    ///
    /// The answer says whether a crate was changed: a crate that does
    /// not exist is not an error, because the user may have deleted it
    /// in another window.
    pub fn update_smart_crate(
        &self,
        id: i64,
        name: &str,
        filter: &SmartCrateFilter,
    ) -> Result<bool> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Database(
                "the name of a smart crate must not be empty".to_string(),
            ));
        }

        let changed = self
            .conn()
            .execute(
                "UPDATE smart_crates
                SET name = ?,
                    bpm_min = ?,
                    bpm_max = ?,
                    key_query = ?,
                    text_query = ?,
                    loudness_min_lufs = ?,
                    loudness_max_lufs = ?
              WHERE id = ?",
                params![
                    name,
                    filter.bpm_min,
                    filter.bpm_max,
                    filter.key_query.as_deref(),
                    filter.text_query.as_deref(),
                    filter.loudness_min_lufs,
                    filter.loudness_max_lufs,
                    id,
                ],
            )
            .map_err(|error| Error::Database(error.to_string()))?;

        Ok(changed > 0)
    }

    /// Every smart crate of the library, in the order they were written.
    pub fn list_smart_crates(&self) -> Result<Vec<SmartCrate>> {
        let mut statement = self
            .conn()
            .prepare(
                "SELECT id, name, bpm_min, bpm_max, key_query, text_query,
                        loudness_min_lufs, loudness_max_lufs, is_default, created_at
                   FROM smart_crates
                  ORDER BY id",
            )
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

    /// One smart crate of the library.
    pub fn get_smart_crate(&self, id: i64) -> Result<SmartCrate> {
        self.conn()
            .query_row(
                "SELECT id, name, bpm_min, bpm_max, key_query, text_query,
                        loudness_min_lufs, loudness_max_lufs, is_default, created_at
                   FROM smart_crates
                  WHERE id = ?",
                params![id],
                crate_from_row,
            )
            .optional()
            .map_err(|error| Error::Database(error.to_string()))?
            .ok_or_else(|| Error::Database(format!("smart crate not found: {id}")))
    }

    /// Delete a smart crate.
    ///
    /// The answer says whether a crate was deleted; the tracks of the
    /// user are never touched by this.
    pub fn delete_smart_crate(&self, id: i64) -> Result<bool> {
        let deleted = self
            .conn()
            .execute("DELETE FROM smart_crates WHERE id = ?", params![id])
            .map_err(|error| Error::Database(error.to_string()))?;
        Ok(deleted > 0)
    }

    /// The tracks of a smart crate.
    ///
    /// The rules are evaluated in the database; the rule about the key
    /// needs the Camelot wheel and is applied by the library on the rows
    /// the database returned.
    pub fn evaluate_smart_crate(&self, id: i64) -> Result<Vec<Track>> {
        let filter = self.get_smart_crate(id)?.filter;
        self.evaluate_smart_crate_filter(&filter)
    }

    /// The tracks that match a set of rules.
    pub fn evaluate_smart_crate_filter(&self, filter: &SmartCrateFilter) -> Result<Vec<Track>> {
        evaluate_filter(self.conn(), filter)
    }
}

// ---------------------------------------------------------------------------
// The helpers
// ---------------------------------------------------------------------------

/// Write a crate into an open connection.
fn insert_crate(
    conn: &Connection,
    name: &str,
    filter: &SmartCrateFilter,
    is_default: bool,
    created_at: i64,
) -> std::result::Result<i64, rusqlite::Error> {
    conn.execute(
        "INSERT INTO smart_crates (
                name, bpm_min, bpm_max, key_query, text_query,
                loudness_min_lufs, loudness_max_lufs, is_default, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            name,
            filter.bpm_min,
            filter.bpm_max,
            filter.key_query.as_deref(),
            filter.text_query.as_deref(),
            filter.loudness_min_lufs,
            filter.loudness_max_lufs,
            i64::from(is_default),
            created_at,
        ],
    )?;

    Ok(conn.last_insert_rowid())
}

/// Read a crate from a row of the query.
fn crate_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SmartCrate> {
    Ok(SmartCrate {
        id: row.get(0)?,
        name: row.get(1)?,
        filter: SmartCrateFilter {
            bpm_min: row.get(2)?,
            bpm_max: row.get(3)?,
            key_query: row.get(4)?,
            text_query: row.get(5)?,
            loudness_min_lufs: row.get(6)?,
            loudness_max_lufs: row.get(7)?,
        },
        is_default: row.get::<_, i64>(8)? != 0,
        created_at: row.get(9)?,
    })
}

/// The tracks that match a set of rules, read from the database.
fn evaluate_filter(conn: &Connection, filter: &SmartCrateFilter) -> Result<Vec<Track>> {
    let (clause, args) = filter_clause(filter);

    let sql = format!(
        "SELECT {TRACK_COLUMNS} FROM tracks WHERE 1=1{clause} \
         ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, title COLLATE NOCASE, id"
    );

    let mut statement = conn
        .prepare(&sql)
        .map_err(|error| Error::Database(error.to_string()))?;

    let rows = statement
        .query_map(rusqlite::params_from_iter(args.iter()), Track::from_row)
        .map_err(|error| Error::Database(error.to_string()))?;

    let mut tracks = Vec::new();
    for row in rows {
        tracks.push(row.map_err(|error| Error::Database(error.to_string()))?);
    }

    // The rule about the key needs the wheel of the keys; it is applied
    // here, on the rows the database returned.
    Ok(tracks
        .into_iter()
        .filter(|track| filter.matches_key(track))
        .collect())
}

/// The WHERE clause of a set of rules and its arguments.
fn filter_clause(filter: &SmartCrateFilter) -> (String, Vec<Value>) {
    let mut clause = String::new();
    let mut args: Vec<Value> = Vec::new();

    if let Some(min) = filter.bpm_min {
        clause.push_str(" AND bpm >= ?");
        args.push((min as f64).into());
    }
    if let Some(max) = filter.bpm_max {
        clause.push_str(" AND bpm <= ?");
        args.push((max as f64).into());
    }
    if let Some(text) = filter
        .text_query
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        clause.push_str(" AND (LOWER(title) LIKE ? ESCAPE '\\'");
        clause.push_str(" OR LOWER(artist) LIKE ? ESCAPE '\\'");
        clause.push_str(" OR LOWER(album) LIKE ? ESCAPE '\\')");
        let pattern = crate::search::like_pattern(&text.to_lowercase());
        args.push(pattern.clone().into());
        args.push(pattern.clone().into());
        args.push(pattern.into());
    }
    if let Some(min) = filter.loudness_min_lufs {
        clause.push_str(" AND loudness_lufs >= ?");
        args.push((min as f64).into());
    }
    if let Some(max) = filter.loudness_max_lufs {
        clause.push_str(" AND loudness_lufs <= ?");
        args.push((max as f64).into());
    }

    (clause, args)
}
