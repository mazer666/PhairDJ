// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! beatgrid.rs — persistence of the beatgrid of a track.
//!
//! Requirements: BPM-002 (beatgrid), BPM-003 (manual override),
//! LIB-009 (analysis state persistence).
//! Acceptance criteria: AC-M4-02 (persisted and read back after a
//! restart), AC-M4-03 (manual override survives a restart),
//! AC-M4-08 (the cache is invalidated when the source file changes).
//!
//! The beatgrid lives in its own table so that it can be invalidated
//! independently of the rest of the analysis: when the content hash of the
//! file changes, the cached grid is stale and must be recomputed.  A manual
//! override is stored in the same row and flagged with `manual_override`,
//! which keeps the detected value and the user value distinguishable.

use phairdj_core::{Result, TrackId};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::connect::{Library, LibraryError};
use crate::schema::{now_unix_ms, AnalysisState};

/// One beatgrid of a track.
///
/// The tempo is stored in beats per minute, the position of the first
/// downbeat in audio frames of `sample_rate`.  Keeping the sample rate
/// next to the frame number makes the position unambiguous, even when the
/// file is re-encoded later.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeatgridRecord {
    /// Track the beatgrid belongs to.
    pub track_id: TrackId,
    /// Tempo in beats per minute.
    pub bpm: f32,
    /// Position of the first downbeat, counted in audio frames.
    pub first_beat_frame: u64,
    /// Sample rate the frame count refers to.
    pub sample_rate: u32,
    /// Whether the detector considered the grid trustworthy.
    pub reliable: bool,
    /// Whether the user replaced the detected values by hand.
    pub manual_override: bool,
    /// Hash of the file content the beatgrid was computed from.
    pub content_hash: String,
    /// Unix time in milliseconds of the last write.
    pub updated_at: i64,
}

impl BeatgridRecord {
    /// Build a detected beatgrid.
    ///
    /// The record starts as *not* reliable and *not* manually overridden;
    /// the analyser raises the flag when it trusts its own result.
    pub fn detected(
        track_id: TrackId,
        bpm: f32,
        first_beat_frame: u64,
        sample_rate: u32,
        content_hash: impl Into<String>,
    ) -> Self {
        Self {
            track_id,
            bpm,
            first_beat_frame,
            sample_rate,
            reliable: false,
            manual_override: false,
            content_hash: content_hash.into(),
            updated_at: 0,
        }
    }

    /// Map a row of the `beatgrids` table to a record.
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let track_id_s: String = row.get(0)?;
        let track_id = TrackId::parse(&track_id_s).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
        Ok(Self {
            track_id,
            bpm: row.get(1)?,
            first_beat_frame: row.get::<_, i64>(2)? as u64,
            sample_rate: row.get::<_, i64>(3)? as u32,
            reliable: row.get::<_, i64>(4)? != 0,
            manual_override: row.get::<_, i64>(5)? != 0,
            content_hash: row.get(6)?,
            updated_at: row.get(7)?,
        })
    }
}

/// The columns of the `beatgrids` table, in the order `from_row` expects.
const BEATGRID_COLUMNS: &str =
    "track_id, bpm, first_beat_frame, sample_rate, reliable, manual_override, content_hash, updated_at";

impl Library {
    /// Store the beatgrid of a track.
    ///
    /// The row is replaced, so writing a new grid for a track that already
    /// has one overwrites the old values.  The tempo is mirrored into
    /// `tracks.bpm` and the analysis state becomes `Done` — the beatgrid
    /// is ready, the deeper analysis may follow.
    ///
    /// The `updated_at` field of the record is written as given; a record
    /// with the timestamp `0` is stamped with the current time instead.
    pub fn set_beatgrid(&self, record: &BeatgridRecord) -> Result<()> {
        validate_beatgrid(record.bpm, record.sample_rate)?;
        let updated_at = if record.updated_at > 0 {
            record.updated_at
        } else {
            now_unix_ms()
        };
        let track_id = record.track_id.to_string();

        // The beatgrid and the tempo of the track belong together; a
        // half-written pair would show a stale tempo on the deck.
        let transaction = self
            .conn()
            .unchecked_transaction()
            .map_err(LibraryError::Sqlite)?;
        transaction
            .execute(
                "INSERT INTO beatgrids (
                    track_id, bpm, first_beat_frame, sample_rate,
                    reliable, manual_override, content_hash, updated_at
                 ) VALUES (?,?,?,?,?,?,?,?)
                 ON CONFLICT(track_id) DO UPDATE SET
                    bpm = excluded.bpm,
                    first_beat_frame = excluded.first_beat_frame,
                    sample_rate = excluded.sample_rate,
                    reliable = excluded.reliable,
                    manual_override = excluded.manual_override,
                    content_hash = excluded.content_hash,
                    updated_at = excluded.updated_at",
                params![
                    track_id,
                    record.bpm,
                    record.first_beat_frame as i64,
                    record.sample_rate as i64,
                    i64::from(record.reliable),
                    i64::from(record.manual_override),
                    record.content_hash,
                    updated_at,
                ],
            )
            .map_err(LibraryError::Sqlite)?;
        transaction
            .execute(
                "UPDATE tracks
                SET bpm = ?,
                    analysis_state = ?,
                    analyzed_at = ?
              WHERE id = ?",
                params![
                    record.bpm,
                    AnalysisState::Done.as_str(),
                    updated_at,
                    track_id,
                ],
            )
            .map_err(LibraryError::Sqlite)?;
        transaction.commit().map_err(LibraryError::Sqlite)?;
        Ok(())
    }

    /// Read the beatgrid of a track.
    ///
    /// Returns `None` when the track has no beatgrid — either because it was
    /// never analysed or because the cached grid was invalidated.
    pub fn get_beatgrid(&self, track_id: TrackId) -> Result<Option<BeatgridRecord>> {
        let record = self
            .conn()
            .query_row(
                &format!("SELECT {BEATGRID_COLUMNS} FROM beatgrids WHERE track_id = ?"),
                params![track_id.to_string()],
                BeatgridRecord::from_row,
            )
            .optional()
            .map_err(LibraryError::Sqlite)?;
        Ok(record)
    }

    /// Replace the beatgrid of a track with a manual override.
    ///
    /// The user states the tempo and the position of the first downbeat;
    /// both are stored with the flag `manual_override`, which separates them
    /// from the detected values.  The content hash of the track is carried
    /// over, so the override is invalidated together with the detected grid
    /// when the file changes.
    pub fn set_manual_beatgrid_override(
        &self,
        track_id: TrackId,
        bpm: f32,
        first_beat_frame: u64,
        sample_rate: u32,
    ) -> Result<()> {
        validate_beatgrid(bpm, sample_rate)?;

        let content_hash = self
            .conn()
            .query_row(
                "SELECT content_hash FROM tracks WHERE id = ?",
                params![track_id.to_string()],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map_err(LibraryError::Sqlite)?
            .ok_or_else(|| LibraryError::NotFound(track_id))?
            .unwrap_or_default();

        let record = BeatgridRecord {
            track_id,
            bpm,
            first_beat_frame,
            sample_rate,
            // A grid the user stated by hand is authoritative.
            reliable: true,
            manual_override: true,
            content_hash,
            updated_at: 0,
        };
        self.set_beatgrid(&record)
    }

    /// Drop the cached beatgrid of a track when the file content changed.
    ///
    /// Returns `true` when a stale beatgrid was found and removed.  The
    /// analysis state of the track goes back to `Pending`, so the analyser
    /// picks the track up again.  A beatgrid whose content hash still
    /// matches the file is kept and reported as valid.
    pub fn invalidate_stale_beatgrid(
        &self,
        track_id: TrackId,
        current_content_hash: &str,
    ) -> Result<bool> {
        let stored_hash: Option<String> = self
            .conn()
            .query_row(
                "SELECT content_hash FROM beatgrids WHERE track_id = ?",
                params![track_id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(LibraryError::Sqlite)?;

        let Some(stored_hash) = stored_hash else {
            // Nothing cached: there is nothing to invalidate.
            return Ok(false);
        };
        if stored_hash == current_content_hash {
            return Ok(false);
        }

        let transaction = self
            .conn()
            .unchecked_transaction()
            .map_err(LibraryError::Sqlite)?;
        transaction
            .execute(
                "DELETE FROM beatgrids WHERE track_id = ?",
                params![track_id.to_string()],
            )
            .map_err(LibraryError::Sqlite)?;
        transaction
            .execute(
                "UPDATE tracks
                SET analysis_state = ?,
                    analyzed_at = NULL
              WHERE id = ?",
                params![AnalysisState::Pending.as_str(), track_id.to_string()],
            )
            .map_err(LibraryError::Sqlite)?;
        transaction.commit().map_err(LibraryError::Sqlite)?;
        Ok(true)
    }
}

/// Reject values that cannot describe a beatgrid.
///
/// A tempo of zero or a sample rate of zero would make every beat
/// calculation meaningless, so such a record is refused instead of being
/// stored.
fn validate_beatgrid(bpm: f32, sample_rate: u32) -> Result<()> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(LibraryError::InvalidBeatgrid {
            detail: format!("the tempo must be a positive number, got {bpm}"),
        }
        .into());
    }
    if sample_rate == 0 {
        return Err(LibraryError::InvalidBeatgrid {
            detail: "the sample rate must be greater than zero".to_string(),
        }
        .into());
    }
    Ok(())
}
