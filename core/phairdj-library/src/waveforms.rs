// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! waveforms.rs — the cached waveform of a track (schema version 8).
//!
//! The waveform of a track is the shape of its material: the lower and
//! the upper bound of every bin of the file.  Computing it means
//! decoding the whole file, so the studio keeps the result in the
//! library and reads it again the next time the track is loaded.  A
//! track that is loaded a second time therefore shows its waveform at
//! once instead of after another round of decoding.
//!
//! The cache belongs to the *file*, not to the track row: it carries
//! the hash of the content it was computed from.  When the file changes,
//! the hash changes with it and the cached waveform no longer matches
//! the expected hash — the cache is invalidated without anybody having
//! to clean it up by hand (the same rule the beatgrid follows).
//!
//! The peaks are stored as pairs: the lower and the upper bound of one
//! bin, one after the other.  The pairs keep the two envelopes
//! together, so a waveform that is read back is the waveform that was
//! measured.

use phairdj_core::{Result, TrackId};
use rusqlite::{params, OptionalExtension};

use crate::connect::{Library, LibraryError};
use crate::schema::now_unix_ms;

// ---------------------------------------------------------------------------
// The schema of the cache
// ---------------------------------------------------------------------------

/// Version 8 statements: the table of the cached waveforms.
///
/// The table is additive: a library of an older build keeps every track
/// it already has, and the waveforms of the user are created empty.
///
/// The foreign key cascades the removal, so a track that leaves the
/// library takes its waveform with it and no dangling waveform is left
/// behind.
pub const SCHEMA_V8: &str = r#"
CREATE TABLE IF NOT EXISTS track_waveforms (
    track_id      TEXT PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    content_hash  TEXT NOT NULL,
    peaks_blob    BLOB NOT NULL,
    sample_rate   INTEGER NOT NULL,
    updated_at    TEXT NOT NULL
);
"#;

/// Version 8: add the table of the cached waveforms.
///
/// The statements are idempotent, so the migration can be applied to a
/// database that already carries the table.
pub fn apply_v8(
    conn: &rusqlite::Connection,
) -> std::result::Result<(), crate::schema::SchemaError> {
    conn.execute_batch(SCHEMA_V8)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// The store of the waveforms
// ---------------------------------------------------------------------------

impl Library {
    /// Store the waveform of a track.
    ///
    /// The row of a track is replaced, so writing a new waveform for a
    /// track that already has one overwrites the old values.  The hash
    /// of the content is stored next to the peaks: it is the promise
    /// that the peaks belong to the file the track points at.
    ///
    /// A track that is not in the library is refused: the foreign key
    /// of the table keeps the waveform with the track it belongs to.
    pub fn set_waveform_peaks(
        &self,
        track_id: TrackId,
        content_hash: &str,
        peaks: &[f32],
        sample_rate: u32,
    ) -> Result<()> {
        if peaks.len() % 2 != 0 {
            return Err(LibraryError::InvalidWaveform {
                detail: format!("the peaks must come in pairs, got {} value(s)", peaks.len()),
            }
            .into());
        }

        let blob = encode_peaks(peaks);
        let updated_at = now_timestamp();

        self.conn()
            .execute(
                "INSERT INTO track_waveforms (
                    track_id, content_hash, peaks_blob, sample_rate, updated_at
                 ) VALUES (?,?,?,?,?)
                 ON CONFLICT(track_id) DO UPDATE SET
                    content_hash = excluded.content_hash,
                    peaks_blob = excluded.peaks_blob,
                    sample_rate = excluded.sample_rate,
                    updated_at = excluded.updated_at",
                params![
                    track_id.to_string(),
                    content_hash,
                    blob,
                    sample_rate as i64,
                    updated_at,
                ],
            )
            .map_err(LibraryError::Sqlite)?;

        Ok(())
    }

    /// The cached waveform of a track.
    ///
    /// The answer is `None` when the track has no cached waveform, or
    /// when the cached waveform was computed from another version of the
    /// file: the expected hash and the stored hash do not match, so the
    /// cache is invalidated and the studio measures the track again.
    ///
    /// The peaks come back in the pairs they were stored in, together
    /// with the sample rate they were measured at.
    pub fn waveform_peaks_for_track(
        &self,
        track_id: TrackId,
        expected_content_hash: &str,
    ) -> Result<Option<(Vec<f32>, u32)>> {
        let row = self
            .conn()
            .query_row(
                "SELECT content_hash, peaks_blob, sample_rate
                   FROM track_waveforms
                  WHERE track_id = ?",
                params![track_id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Vec<u8>>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(LibraryError::Sqlite)?;

        let Some((stored_hash, blob, sample_rate)) = row else {
            return Ok(None);
        };

        if stored_hash != expected_content_hash {
            // The file changed since the waveform was computed: the cache
            // belongs to another version of the track.
            return Ok(None);
        }

        let peaks = decode_peaks(&blob)?;
        Ok(Some((peaks, sample_rate as u32)))
    }

    /// Drop the cached waveform of a track.
    ///
    /// The answer says whether a waveform was found and removed.
    pub fn delete_waveform_peaks(&self, track_id: TrackId) -> Result<bool> {
        let deleted = self
            .conn()
            .execute(
                "DELETE FROM track_waveforms WHERE track_id = ?",
                params![track_id.to_string()],
            )
            .map_err(LibraryError::Sqlite)?;
        Ok(deleted > 0)
    }
}

// ---------------------------------------------------------------------------
// The form of the peaks
// ---------------------------------------------------------------------------

/// The bytes of the peaks.
///
/// Every value is stored as a little-endian `f32`; the pairs keep their
/// order, so the waveform can be read back exactly as it was measured.
fn encode_peaks(peaks: &[f32]) -> Vec<u8> {
    let mut blob = Vec::with_capacity(peaks.len() * 4);
    for peak in peaks {
        blob.extend_from_slice(&peak.to_le_bytes());
    }
    blob
}

/// The peaks of a stored waveform.
///
/// A blob that is not a whole number of `f32` values is refused: a
/// half-written waveform would be drawn wrong, and a wrong waveform is
/// worse than no waveform at all.
fn decode_peaks(blob: &[u8]) -> Result<Vec<f32>> {
    if blob.len() % 4 != 0 {
        return Err(LibraryError::InvalidWaveform {
            detail: format!(
                "the stored waveform holds {} byte(s), which is not a whole number of values",
                blob.len()
            ),
        }
        .into());
    }

    let mut peaks = Vec::with_capacity(blob.len() / 4);
    for chunk in blob.chunks_exact(4) {
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(chunk);
        peaks.push(f32::from_le_bytes(bytes));
    }
    Ok(peaks)
}

// ---------------------------------------------------------------------------
// The time of the last write
// ---------------------------------------------------------------------------

/// The time of the last write, as a text of the ISO 8601 form.
///
/// The stamp is written in UTC, so that the row of a waveform can be
/// read without knowing the time zone of the machine.
fn now_timestamp() -> String {
    let seconds = now_unix_ms() / 1_000;
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        (rest % 3_600) / 60,
        rest % 60
    )
}

/// The calendar day of a number of days since the Unix epoch.
///
/// The conversion follows the well known algorithm of Howard Hinnant:
/// the days are counted in 400 year eras, so the leap years fall where
/// they belong.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        (month_index + 3) as u32
    } else {
        (month_index - 9) as u32
    };
    let year = if month <= 2 { year + 1 } else { year };

    (year, month, day)
}

// ---------------------------------------------------------------------------
// The tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_peaks_are_stored_as_little_endian_values() {
        let peaks = vec![-0.5_f32, 0.25, 1.0, -1.0];
        let blob = encode_peaks(&peaks);

        assert_eq!(blob.len(), peaks.len() * 4);
        assert_eq!(blob[0], 0);
        assert_eq!(blob[1], 0);
        assert_eq!(blob[2], 0);
        assert_eq!(blob[3], 0xBF);
    }

    #[test]
    fn the_peaks_come_back_as_they_went_in() {
        let peaks = vec![-0.5_f32, 0.25, 1.0, -1.0];
        assert_eq!(decode_peaks(&encode_peaks(&peaks)).expect("peaks"), peaks);
    }

    #[test]
    fn a_broken_blob_is_refused() {
        let error = decode_peaks(&[0, 1, 2]).expect_err("a broken blob must be refused");
        assert!(error.to_string().contains("waveform"));
    }

    #[test]
    fn the_epoch_is_the_first_of_january_1970() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    }
}
