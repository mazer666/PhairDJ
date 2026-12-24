// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phrases.rs — the musical phrases of a track in the database (BPM-004).
//!
//! Acceptance criterion BPM-004.2: every detected section is stored with
//! a start time, an end time, a kind and a confidence value in the
//! database.
//!
//! The phrases live in a table of their own: a track has many phrases,
//! and every phrase belongs to exactly one track.  The foreign key
//! cascades the removal, so a track that leaves the library takes its
//! phrases with it and no dangling phrase is left behind.
//!
//! The phrases are the measurement of the *track*, not of a file: they
//! are replaced as a whole, so a track never carries the phrases of two
//! measurements at the same time.

use phairdj_core::{Result, TrackId};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

use crate::connect::{Library, LibraryError};
use crate::schema::SchemaError;

// ---------------------------------------------------------------------------
// The schema of the phrases
// ---------------------------------------------------------------------------

/// Version 7 statements: the table of the phrases.
///
/// The table is additive: a library of an older build keeps every track
/// it already has, and the phrases of the user are created empty.
///
/// The `position_index` is the place of the phrase in the track: it
/// keeps the order of the sections stable, even when two sections start
/// at the same time.
pub const SCHEMA_V7: &str = r#"
CREATE TABLE IF NOT EXISTS track_phrases (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    track_id        TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    position_index  INTEGER NOT NULL,
    kind            TEXT NOT NULL,
    label           TEXT NOT NULL,
    start_seconds   REAL NOT NULL,
    end_seconds     REAL NOT NULL,
    start_frame     INTEGER NOT NULL,
    confidence      REAL NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_track_phrases_track
    ON track_phrases(track_id, position_index);
"#;

/// Version 7: add the table of the phrases.
///
/// The statements are idempotent, so the migration can be applied to a
/// database that already carries the table.
pub fn apply_v7(conn: &Connection) -> std::result::Result<(), SchemaError> {
    conn.execute_batch(SCHEMA_V7)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// The kind of a section
// ---------------------------------------------------------------------------

/// The kind of a section of a track.
///
/// The vocabulary is the one the studio works with: an **Intro**, a
/// **Verse**, a **Build**, a **Drop**, a **Break** and an **Outro**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SectionKind {
    /// The quiet part at the beginning of a track.
    Intro,
    /// The part that carries the song between the bigger moments.
    Verse,
    /// The part that gathers energy towards a drop.
    Build,
    /// The loudest part of a track.
    Drop,
    /// The quiet part behind a drop.
    Break,
    /// The quiet part at the end of a track.
    Outro,
}

impl SectionKind {
    /// The value stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            SectionKind::Intro => "intro",
            SectionKind::Verse => "verse",
            SectionKind::Build => "build",
            SectionKind::Drop => "drop",
            SectionKind::Break => "break",
            SectionKind::Outro => "outro",
        }
    }

    /// The name of the section, as the interface shows it.
    pub fn name(self) -> &'static str {
        match self {
            SectionKind::Intro => "Intro",
            SectionKind::Verse => "Verse",
            SectionKind::Build => "Build",
            SectionKind::Drop => "Drop",
            SectionKind::Break => "Break",
            SectionKind::Outro => "Outro",
        }
    }

    /// Parse a stored value.
    ///
    /// A value that the library does not know is `None`: a row of an
    /// unknown kind is not guessed at.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "intro" => Some(SectionKind::Intro),
            "verse" => Some(SectionKind::Verse),
            "build" => Some(SectionKind::Build),
            "drop" => Some(SectionKind::Drop),
            "break" => Some(SectionKind::Break),
            "outro" => Some(SectionKind::Outro),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// A stored phrase
// ---------------------------------------------------------------------------

/// One phrase of a track, as it is stored in the database.
///
/// The phrase carries a start and an end in seconds, the frame of its
/// start in the frames of the engine and the certainty of its naming.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredPhrase {
    /// The track the phrase belongs to.
    pub track_id: TrackId,
    /// The place of the phrase in the track.
    pub position_index: u32,
    /// The kind of the section.
    pub kind: SectionKind,
    /// The name shown on the pill of the section.
    pub label: String,
    /// The start of the phrase in seconds.
    pub start_seconds: f32,
    /// The end of the phrase in seconds.
    pub end_seconds: f32,
    /// The start of the phrase in the frames of the engine.
    pub start_frame: u64,
    /// How certain the naming is, between 0.0 and 1.0.
    pub confidence: f32,
}

/// The columns of the `track_phrases` table, in the order `from_row` expects.
const PHRASE_COLUMNS: &str = "track_id, position_index, kind, label, start_seconds, \
     end_seconds, start_frame, confidence";

impl StoredPhrase {
    /// Map a row of the `track_phrases` table to a phrase.
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let track_id_s: String = row.get(0)?;
        let track_id = TrackId::parse(&track_id_s).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;

        let kind_s: String = row.get(2)?;
        let kind = SectionKind::parse(&kind_s).ok_or_else(|| {
            rusqlite::Error::FromSqlConversionFailure(
                2,
                rusqlite::types::Type::Text,
                Box::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("the phrase kind {kind_s:?} is not known"),
                )),
            )
        })?;

        Ok(Self {
            track_id,
            position_index: row.get::<_, i64>(1)? as u32,
            kind,
            label: row.get(3)?,
            start_seconds: row.get(4)?,
            end_seconds: row.get(5)?,
            start_frame: row.get::<_, i64>(6)? as u64,
            confidence: row.get(7)?,
        })
    }
}

// ---------------------------------------------------------------------------
// The phrases of the library
// ---------------------------------------------------------------------------

impl Library {
    /// Store the phrases of a track.
    ///
    /// The phrases of the track are replaced as a whole: the rows of the
    /// track are removed first and the new ones are written in the same
    /// transaction, so a track never carries the phrases of two
    /// measurements at the same time.
    ///
    /// A track that is not in the library is refused: the foreign key
    /// of the table keeps the phrases with the track they belong to.
    pub fn set_phrases(&self, track_id: TrackId, phrases: &[StoredPhrase]) -> Result<()> {
        let track_id = track_id.to_string();

        // The library hands out &self, so the transaction is the unchecked
        // variant; the library owns exactly one connection.
        let transaction = self
            .conn()
            .unchecked_transaction()
            .map_err(LibraryError::Sqlite)?;

        transaction
            .execute(
                "DELETE FROM track_phrases WHERE track_id = ?",
                params![track_id],
            )
            .map_err(LibraryError::Sqlite)?;

        {
            let mut statement = transaction
                .prepare(
                    "INSERT INTO track_phrases (
                        track_id, position_index, kind, label,
                        start_seconds, end_seconds, start_frame, confidence
                     ) VALUES (?,?,?,?,?,?,?,?)",
                )
                .map_err(LibraryError::Sqlite)?;

            for phrase in phrases {
                statement
                    .execute(params![
                        track_id,
                        phrase.position_index as i64,
                        phrase.kind.as_str(),
                        phrase.label,
                        phrase.start_seconds,
                        phrase.end_seconds,
                        phrase.start_frame as i64,
                        phrase.confidence,
                    ])
                    .map_err(LibraryError::Sqlite)?;
            }
        }

        transaction.commit().map_err(LibraryError::Sqlite)?;
        Ok(())
    }

    /// The phrases of a track, in the order of the track.
    ///
    /// The list is empty when the track has no phrases: a track that was
    /// never measured has none.
    pub fn phrases_for_track(&self, track_id: TrackId) -> Result<Vec<StoredPhrase>> {
        let mut statement = self
            .conn()
            .prepare(&format!(
                "SELECT {PHRASE_COLUMNS} FROM track_phrases
                  WHERE track_id = ?
                  ORDER BY position_index, start_seconds"
            ))
            .map_err(LibraryError::Sqlite)?;

        let rows = statement
            .query_map(params![track_id.to_string()], StoredPhrase::from_row)
            .map_err(LibraryError::Sqlite)?;

        let mut phrases = Vec::new();
        for row in rows {
            phrases.push(row.map_err(LibraryError::Sqlite)?);
        }
        Ok(phrases)
    }

    /// Drop the phrases of a track.
    ///
    /// The answer says whether phrases were found and removed.
    pub fn delete_phrases(&self, track_id: TrackId) -> Result<bool> {
        let deleted = self
            .conn()
            .execute(
                "DELETE FROM track_phrases WHERE track_id = ?",
                params![track_id.to_string()],
            )
            .map_err(LibraryError::Sqlite)?;
        Ok(deleted > 0)
    }
}
