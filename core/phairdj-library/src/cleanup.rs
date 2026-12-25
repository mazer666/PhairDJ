// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! cleanup.rs — the tracks that no music folder covers any more.
//!
//! A folder that the DJ takes out of the library leaves its tracks
//! behind in the database: they are orphans.  The helpers here remove
//! them — and only them:
//!
//!   * a track whose file lives under another folder of the library
//!     stays: the folder still covers it,
//!   * a track that is loaded on a deck stays: the set of the DJ is
//!     never broken while it plays,
//!   * every other track under the folder leaves the library.
//!
//! The audio files of the user are never touched.  Only the rows of
//! the library go, and with them the rows that belong to them: the
//! beatgrid, the phrases, the waveform and the cue points of the
//! track leave with it, so that no dangling row is left behind.

use std::path::{Path, PathBuf};

use phairdj_core::{Error, Result, TrackId};
use rusqlite::params;

use crate::connect::Library;

/// What a cleanup did to the library.
///
/// The report names every track that was removed and every track that
/// stayed, with the reason why it stayed: the DJ must be able to see
/// that a track on a deck was kept on purpose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemovalReport {
    /// The tracks that were removed from the library.
    pub removed: Vec<TrackId>,
    /// The tracks that stayed, because a deck plays them.
    pub kept_on_deck: Vec<TrackId>,
    /// The tracks that stayed, because another folder still covers them.
    pub kept_covered: Vec<TrackId>,
}

impl RemovalReport {
    /// The number of the tracks that were removed.
    pub fn removed_count(&self) -> usize {
        self.removed.len()
    }

    /// The number of the tracks that stayed.
    pub fn kept_count(&self) -> usize {
        self.kept_on_deck.len() + self.kept_covered.len()
    }

    /// Whether the cleanup removed nothing.
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty()
    }
}

impl Library {
    /// Remove the tracks that live under `folder` and under no other
    /// folder of the library.
    ///
    /// A track is removed when
    ///
    ///   * its file lives under `folder`, and
    ///   * no other root of `remaining_roots` covers its file, and
    ///   * it is not one of the `protected` tracks.
    ///
    /// The `protected` tracks are the ones a deck plays: they stay in
    /// the library, so that the set of the DJ keeps playing while the
    /// cleanup runs.
    ///
    /// A library without any root keeps every track: without a folder
    /// of its own the library knows nothing about its tracks, and a
    /// cleanup must not empty it.
    pub fn remove_tracks_in_folder(
        &self,
        folder: &Path,
        remaining_roots: &[PathBuf],
        protected: &[TrackId],
    ) -> Result<RemovalReport> {
        let mut report = RemovalReport::default();
        let candidates = self.tracks_with_paths()?;

        for (id, path) in candidates {
            if !path.starts_with(folder) {
                continue;
            }

            if protected.contains(&id) {
                report.kept_on_deck.push(id);
                continue;
            }

            if remaining_roots.iter().any(|root| path.starts_with(root)) {
                report.kept_covered.push(id);
                continue;
            }

            report.removed.push(id);
        }

        self.delete_tracks(&report.removed)?;
        Ok(report)
    }

    /// Remove the tracks that live under none of the roots of the
    /// library.
    ///
    /// The tracks are the orphans of the library: the folders that are
    /// configured do not cover them any more.  The `protected` tracks
    /// — the ones a deck plays — stay in the library.
    ///
    /// A library without any root keeps every track: without a folder
    /// of its own the library knows nothing about its tracks, and a
    /// cleanup must not empty it.
    pub fn remove_tracks_outside_roots(
        &self,
        roots: &[PathBuf],
        protected: &[TrackId],
    ) -> Result<RemovalReport> {
        let mut report = RemovalReport::default();

        if roots.is_empty() {
            return Ok(report);
        }

        for (id, path) in self.tracks_with_paths()? {
            if roots.iter().any(|root| path.starts_with(root)) {
                continue;
            }

            if protected.contains(&id) {
                report.kept_on_deck.push(id);
                continue;
            }

            report.removed.push(id);
        }

        self.delete_tracks(&report.removed)?;
        Ok(report)
    }

    /// Every track of the library with the path of its file.
    fn tracks_with_paths(&self) -> Result<Vec<(TrackId, PathBuf)>> {
        let mut statement = self
            .conn
            .prepare("SELECT id, path FROM tracks")
            .map_err(|error| Error::Database(error.to_string()))?;
        let rows = statement
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let path: String = row.get(1)?;
                Ok((id, path))
            })
            .map_err(|error| Error::Database(error.to_string()))?;

        let mut tracks = Vec::new();
        for row in rows {
            let (id, path) = row.map_err(|error| Error::Database(error.to_string()))?;
            let id = TrackId::parse(&id).map_err(|error| Error::Database(error.to_string()))?;
            tracks.push((id, PathBuf::from(path)));
        }
        Ok(tracks)
    }

    /// Delete the given tracks from the library, in one transaction.
    ///
    /// The rows that belong to a track leave with it: the foreign keys
    /// of the schema carry the beatgrid, the phrases, the waveform, the
    /// cue points and the membership of the manual crates with the
    /// track.
    fn delete_tracks(&self, ids: &[TrackId]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }

        // The library hands out &self, so the transaction is the
        // unchecked variant; the library owns exactly one connection.
        let transaction = self
            .conn
            .unchecked_transaction()
            .map_err(|error| Error::Database(error.to_string()))?;
        for id in ids {
            transaction
                .execute("DELETE FROM tracks WHERE id = ?", params![id.to_string()])
                .map_err(|error| Error::Database(error.to_string()))?;
        }
        transaction
            .commit()
            .map_err(|error| Error::Database(error.to_string()))?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Track;

    /// A library with the given tracks, and the directory they live in.
    fn library_with(paths: &[PathBuf]) -> (tempfile::TempDir, Library) {
        let directory = tempfile::tempdir().expect("tmpdir");
        let library = Library::open(directory.path().join("library.db")).expect("open");

        for path in paths {
            let mut track = Track::new_from_path(path.to_string_lossy().to_string());
            track.content_hash = Some(format!("hash-{}", path.display()));
            library.insert_track(&track).expect("insert");
        }

        (directory, library)
    }

    #[test]
    fn a_track_under_the_folder_leaves_the_library() {
        let (directory, library) = library_with(&[PathBuf::from("/music/old/song.flac")]);
        let folder = directory.path().join("old");

        let report = library
            .remove_tracks_in_folder(&folder, &[], &[])
            .expect("cleanup");

        assert_eq!(report.removed_count(), 0, "the track lives elsewhere");
        assert_eq!(library.count().expect("count"), 1);
    }

    #[test]
    fn a_track_under_the_removed_folder_is_removed() {
        let folder = PathBuf::from("/music/old");
        let (_directory, library) = library_with(&[folder.join("song.flac")]);

        let report = library
            .remove_tracks_in_folder(&folder, &[], &[])
            .expect("cleanup");

        assert_eq!(report.removed_count(), 1);
        assert!(report.kept_count() == 0);
        assert_eq!(library.count().expect("count"), 0);
    }

    #[test]
    fn a_track_that_another_folder_covers_stays() {
        // The folder that is removed lies inside another folder of the
        // library: the other folder still covers the track.
        let folder = PathBuf::from("/music/old");
        let other = PathBuf::from("/music");
        let (_directory, library) = library_with(&[folder.join("song.flac")]);

        let report = library
            .remove_tracks_in_folder(&folder, std::slice::from_ref(&other), &[])
            .expect("cleanup");

        assert_eq!(report.removed_count(), 0);
        assert_eq!(report.kept_covered.len(), 1);
        assert_eq!(library.count().expect("count"), 1);
    }

    #[test]
    fn a_track_of_another_folder_is_not_touched_at_all() {
        let folder = PathBuf::from("/music/old");
        let other = PathBuf::from("/music/other");
        let (_directory, library) = library_with(&[other.join("song.flac")]);

        let report = library
            .remove_tracks_in_folder(&folder, std::slice::from_ref(&other), &[])
            .expect("cleanup");

        assert_eq!(report.removed_count(), 0);
        assert_eq!(report.kept_count(), 0);
        assert_eq!(library.count().expect("count"), 1);
    }

    #[test]
    fn a_track_that_a_deck_plays_stays() {
        let folder = PathBuf::from("/music/old");
        let (_directory, library) = library_with(&[folder.join("song.flac")]);
        let id = library.recent(1).expect("recent")[0].id;

        let report = library
            .remove_tracks_in_folder(&folder, &[], &[id])
            .expect("cleanup");

        assert_eq!(report.removed_count(), 0);
        assert_eq!(report.kept_on_deck, vec![id]);
        assert_eq!(library.count().expect("count"), 1);
    }

    #[test]
    fn a_track_outside_the_roots_of_the_library_is_an_orphan() {
        let root = PathBuf::from("/music/kept");
        let orphan = PathBuf::from("/music/orphan/song.flac");
        let (_directory, library) = library_with(&[root.join("song.flac"), orphan]);

        let report = library
            .remove_tracks_outside_roots(&[root], &[])
            .expect("cleanup");

        assert_eq!(report.removed_count(), 1);
        assert_eq!(library.count().expect("count"), 1);
    }

    #[test]
    fn a_library_without_a_root_keeps_every_track() {
        let (_directory, library) = library_with(&[PathBuf::from("/music/song.flac")]);

        let report = library
            .remove_tracks_outside_roots(&[], &[])
            .expect("cleanup");

        assert!(report.is_empty());
        assert_eq!(library.count().expect("count"), 1);
    }

    #[test]
    fn the_rows_of_a_removed_track_leave_with_it() {
        let folder = PathBuf::from("/music/old");
        let (_directory, library) = library_with(&[folder.join("song.flac")]);
        let id = library.recent(1).expect("recent")[0].id;

        library
            .set_hot_cue(id, &crate::hot_cues::StoredHotCue::new(0, 1000))
            .expect("the cue point of the track");

        library
            .remove_tracks_in_folder(&folder, &[], &[])
            .expect("cleanup");

        let cues: i64 = library
            .conn()
            .query_row("SELECT COUNT(*) FROM track_hot_cues", [], |row| row.get(0))
            .expect("the number of the cue points");
        assert_eq!(cues, 0, "no dangling cue point is left behind");
    }
}
