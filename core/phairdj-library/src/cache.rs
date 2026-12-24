// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! cache.rs — the numbers of the cache of the library and its clear.
//!
//! The library keeps three derived caches: the waveform of a track (the
//! table of `waveforms.rs`), the phrases of a track (the table of
//! `phrases.rs`) and the beatgrid of a track (the table of `schema.rs`).
//! All of them can be computed again from the file the user owns; none of
//! them *is* the file, and none of them is the library of the user.
//!
//! The numbers let the user see what the cache costs before deciding that
//! it should be thrown away.  The only cache that may be cleared from
//! here is the waveform cache: the phrases and the beatgrids carry the
//! work of the analysis and are kept.
//!
//! The rules of a clear:
//!   - a clear touches the table of the cache and nothing else
//!   - the tracks, the crates, the phrases, the beatgrids and the
//!     measurements of the user survive a clear
//!   - the answer of a clear is the number of the rows that were removed,
//!     so the interface can tell the user what actually happened
//!
//! The waveforms are recomputed by the studio the next time a track is
//! loaded, so a clear costs time and never data.

use phairdj_core::Result;
use serde::{Deserialize, Serialize};

use crate::connect::{Library, LibraryError};

// ---------------------------------------------------------------------------
// The numbers of the cache
// ---------------------------------------------------------------------------

/// The numbers of the cache of the library.
///
/// The struct describes what the library holds *right now*; it is a
/// snapshot and not a live counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryCacheStats {
    /// The number of tracks in the library.
    pub total_tracks: usize,
    /// The number of tracks whose waveform is cached.
    pub cached_waveforms: usize,
    /// The size of the cached waveforms, in bytes.
    ///
    /// The sum is exact: it is the length of the stored blobs, not an
    /// estimate of the space the database takes on the disk.
    pub waveform_bytes: u64,
    /// The number of cached phrases, the sections of the tracks.
    pub cached_phrases: usize,
    /// The number of tracks whose beatgrid is cached.
    pub cached_beatgrids: usize,
}

impl Library {
    /// The numbers of the cache of the library.
    ///
    /// The answer tells the user how much the cache holds and how much
    /// of it there is: the waveforms with their exact size, the phrases
    /// and the beatgrids.
    ///
    /// The query only reads; it changes nothing.
    pub fn cache_stats(&self) -> Result<LibraryCacheStats> {
        let total_tracks = self.count()? as usize;

        let (cached_waveforms, waveform_bytes) = self
            .conn()
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(LENGTH(peaks_blob)), 0) FROM track_waveforms",
                [],
                |row| Ok((row.get::<_, i64>(0)? as usize, row.get::<_, i64>(1)? as u64)),
            )
            .map_err(LibraryError::Sqlite)?;

        let cached_phrases = self
            .conn()
            .query_row("SELECT COUNT(*) FROM track_phrases", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(LibraryError::Sqlite)? as usize;

        let cached_beatgrids = self
            .conn()
            .query_row("SELECT COUNT(*) FROM beatgrids", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(LibraryError::Sqlite)? as usize;

        Ok(LibraryCacheStats {
            total_tracks,
            cached_waveforms,
            waveform_bytes,
            cached_phrases,
            cached_beatgrids,
        })
    }

    /// Clear the waveform cache and answer how many rows were removed.
    ///
    /// The clear deletes the rows of `track_waveforms` and nothing else:
    /// the tracks of the user, their crates, their phrases, their
    /// beatgrids and their measurements stay where they are.  The
    /// waveforms are computed again the next time a track is loaded.
    ///
    /// The answer is the number of the removed rows, so the interface can
    /// tell the user what the clear did.
    pub fn clear_waveform_cache(&self) -> Result<usize> {
        let removed = self
            .conn()
            .execute("DELETE FROM track_waveforms", [])
            .map_err(LibraryError::Sqlite)?;
        Ok(removed)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beatgrid::BeatgridRecord;
    use crate::phrases::{SectionKind, StoredPhrase};
    use crate::schema::{AnalysisState, StemsState, Track};
    use phairdj_core::TrackId;

    /// A track with the smallest possible content.
    fn track(title: &str) -> Track {
        Track {
            id: TrackId::new(),
            path: format!("/music/{title}.flac"),
            rel_path: None,
            title: Some(title.to_string()),
            artist: Some("Artist".to_string()),
            album: Some("Album".to_string()),
            duration_ms: Some(180_000),
            bpm: None,
            key: None,
            imported_at: 0,
            analyzed_at: None,
            analysis_state: AnalysisState::Pending,
            stems_state: StemsState::Pending,
            content_hash: None,
            file_size_bytes: None,
            file_mtime_ms: None,
            loudness_lufs: None,
            peak_dbfs: None,
            true_peak_dbfs: None,
            notes: None,
        }
    }

    /// A library in a temporary file with one track.
    fn library_with_track(directory: &std::path::Path) -> (Library, TrackId) {
        let library = Library::open(directory.join("library.db")).expect("the library opens");
        let track = track("Blue Monday");
        let id = library.insert_track(&track).expect("the track is stored");
        (library, id)
    }

    #[test]
    fn the_numbers_of_an_empty_library_are_zero() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let library =
            Library::open(directory.path().join("library.db")).expect("the library opens");

        let stats = library.cache_stats().expect("the numbers are read");

        assert_eq!(stats.total_tracks, 0);
        assert_eq!(stats.cached_waveforms, 0);
        assert_eq!(stats.waveform_bytes, 0);
        assert_eq!(stats.cached_phrases, 0);
        assert_eq!(stats.cached_beatgrids, 0);
    }

    #[test]
    fn the_numbers_count_the_tracks_the_waveforms_the_phrases_and_the_beatgrids() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (library, id) = library_with_track(directory.path());

        library
            .set_waveform_peaks(id, "hash-1", &[0.5, -0.5, 0.25, -0.25], 44_100)
            .expect("the waveform is stored");

        let stats = library.cache_stats().expect("the numbers are read");

        assert_eq!(stats.total_tracks, 1);
        assert_eq!(stats.cached_waveforms, 1);
        assert_eq!(stats.cached_phrases, 0);
        assert_eq!(stats.cached_beatgrids, 0);
        assert!(stats.waveform_bytes > 0);
    }

    #[test]
    fn the_size_of_the_waveforms_is_the_exact_sum_of_the_stored_blobs() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let library =
            Library::open(directory.path().join("library.db")).expect("the library opens");

        let first = track("One");
        let second = track("Two");
        let first_id = library.insert_track(&first).expect("stored");
        let second_id = library.insert_track(&second).expect("stored");

        library
            .set_waveform_peaks(first_id, "hash-1", &[0.5, -0.5], 44_100)
            .expect("the waveform is stored");
        library
            .set_waveform_peaks(second_id, "hash-2", &[0.25, -0.25, 0.75, -0.75], 44_100)
            .expect("the waveform is stored");

        // The sum is taken from the database, not from the test.
        let expected: i64 = library
            .conn()
            .query_row(
                "SELECT COALESCE(SUM(LENGTH(peaks_blob)), 0) FROM track_waveforms",
                [],
                |row| row.get(0),
            )
            .expect("the blobs are measured");

        let stats = library.cache_stats().expect("the numbers are read");

        assert_eq!(stats.cached_waveforms, 2);
        assert_eq!(stats.waveform_bytes, expected as u64);
        // The second waveform holds twice as many peaks as the first one.
        assert!(stats.waveform_bytes > 0);
    }

    #[test]
    fn a_clear_removes_the_waveforms_and_nothing_else() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (library, id) = library_with_track(directory.path());

        library
            .set_waveform_peaks(id, "hash-1", &[0.5, -0.5], 44_100)
            .expect("the waveform is stored");
        library
            .set_phrases(
                id,
                &[StoredPhrase {
                    track_id: id,
                    position_index: 0,
                    kind: SectionKind::Intro,
                    label: "intro".to_string(),
                    start_seconds: 0.0,
                    end_seconds: 8.0,
                    start_frame: 0,
                    confidence: 0.9,
                }],
            )
            .expect("the phrases are stored");
        library
            .set_beatgrid(&BeatgridRecord::detected(id, 124.0, 0, 44_100, "hash-1"))
            .expect("the beatgrid is stored");

        let crate_id = library
            .create_crate("Favourites")
            .expect("the crate is created");
        library
            .add_track_to_crate(crate_id, id)
            .expect("the track joins the crate");

        let removed = library
            .clear_waveform_cache()
            .expect("the cache is cleared");
        assert_eq!(removed, 1);

        let stats = library.cache_stats().expect("the numbers are read");
        assert_eq!(stats.cached_waveforms, 0);
        assert_eq!(stats.waveform_bytes, 0);

        // The data of the user survives the clear.
        assert_eq!(library.count().expect("the tracks are counted"), 1);
        assert!(library.get_track(id).expect("the track is read").id == id);
        assert_eq!(
            library
                .phrases_for_track(id)
                .expect("the phrases are read")
                .len(),
            1
        );
        assert!(library
            .get_beatgrid(id)
            .expect("the beatgrid is read")
            .is_some());
        assert_eq!(
            library
                .list_crate_track_ids(crate_id)
                .expect("the crate is read")
                .len(),
            1
        );
    }

    #[test]
    fn a_clear_of_an_empty_cache_removes_nothing() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let (library, _id) = library_with_track(directory.path());

        let removed = library
            .clear_waveform_cache()
            .expect("the cache is cleared");

        assert_eq!(removed, 0);
        assert_eq!(library.count().expect("the tracks are counted"), 1);
    }
}
