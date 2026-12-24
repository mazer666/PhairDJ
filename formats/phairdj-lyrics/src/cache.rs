// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The local lyrics cache (LYR-001).
//!
//! A resolved lyric set is stored as a small JSON document in the cache
//! directory of the application, one file per track.  The cache belongs to
//! the user: the files are written with mode 0600 and a symbolic link in
//! the place of a cache file is refused (SEC-004).
//!
//! The cache never holds anything that the user did not put there: it
//! stores the timed lines of a track and the identifier of the track.

use std::path::{Path, PathBuf};

use phairdj_core::TrackId;
use serde::{Deserialize, Serialize};

use crate::{storage, LyricLine, Lyrics, LyricsError, LyricsSource, Result};

/// The version of the cache document format.
///
/// A document with another version is not read: the cache is a cache, and
/// a stale entry may simply be fetched again.
const CACHE_DOCUMENT_VERSION: u32 = 1;

/// The extension of a cache file.
const CACHE_EXTENSION: &str = "json";

/// The document that is written into the cache.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheDocument {
    /// The version of the document format.
    version: u32,
    /// The track the lyrics belong to.
    track_id: TrackId,
    /// The timed lines of the track.
    lines: Vec<LyricLine>,
}

/// The path of the cache file of a track.
pub fn cache_path(cache_dir: &Path, track: TrackId) -> PathBuf {
    cache_dir.join(format!("{track}.{CACHE_EXTENSION}"))
}

/// Read the cached lyrics of a track.
///
/// A missing cache file is reported as `None`; a track that was never
/// resolved has no cache entry.  A symbolic link is refused.
pub fn load(cache_dir: &Path, track: TrackId) -> Result<Option<Lyrics>> {
    let path = cache_path(cache_dir, track);
    let Some(text) = storage::read_text(&path)? else {
        return Ok(None);
    };

    let document: CacheDocument =
        serde_json::from_str(&text).map_err(|error| LyricsError::InvalidCache {
            reason: format!("{}: {error}", path.display()),
        })?;

    if document.version != CACHE_DOCUMENT_VERSION {
        return Err(LyricsError::InvalidCache {
            reason: format!(
                "{}: unsupported cache version {}",
                path.display(),
                document.version
            ),
        });
    }

    Ok(Some(Lyrics::new(
        document.track_id,
        // The document was read from the cache, so that is where the
        // lyrics come from — whatever wrote it (LYR-002).
        LyricsSource::Cache,
        document.lines,
    )))
}

/// Write the lyrics of a track into the cache.
///
/// The cache directory is created when it is missing.  The document is
/// written atomically, so a reader never sees a half-written file.
pub fn store(cache_dir: &Path, lyrics: &Lyrics) -> Result<()> {
    storage::ensure_private_dir(cache_dir)?;

    let document = CacheDocument {
        version: CACHE_DOCUMENT_VERSION,
        track_id: lyrics.track_id,
        lines: lyrics.lines.clone(),
    };
    let text =
        serde_json::to_string_pretty(&document).map_err(|error| LyricsError::InvalidCache {
            reason: error.to_string(),
        })?;

    storage::write_private_atomic(&cache_path(cache_dir, lyrics.track_id), &text)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// A lyric set with two lines.
    fn sample_lyrics(track: TrackId) -> Lyrics {
        Lyrics {
            track_id: track,
            source: LyricsSource::Sidecar,
            lines: vec![
                LyricLine {
                    start_ms: 1_000,
                    end_ms: 2_000,
                    text: "First".into(),
                },
                LyricLine {
                    start_ms: 2_000,
                    end_ms: 4_000,
                    text: "Second".into(),
                },
            ],
        }
    }

    #[test]
    fn a_stored_document_is_read_back() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let track = TrackId::new();
        let lyrics = sample_lyrics(track);

        store(directory.path(), &lyrics).expect("store");
        let loaded = load(directory.path(), track)
            .expect("load")
            .expect("the document must be there");

        assert_eq!(loaded.track_id, track);
        assert_eq!(loaded.lines, lyrics.lines);
    }

    #[test]
    fn a_loaded_document_reports_the_cache_as_its_source() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let track = TrackId::new();
        store(directory.path(), &sample_lyrics(track)).expect("store");

        let loaded = load(directory.path(), track)
            .expect("load")
            .expect("the document must be there");
        assert_eq!(loaded.source, LyricsSource::Cache);
    }

    #[test]
    fn a_track_without_a_cache_entry_is_reported_as_absent() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        assert_eq!(load(directory.path(), TrackId::new()).expect("load"), None);
    }

    #[test]
    fn the_cache_file_is_private_to_the_owner() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let track = TrackId::new();
        store(directory.path(), &sample_lyrics(track)).expect("store");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = cache_path(directory.path(), track);
            let mode = std::fs::metadata(&path)
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "the cache must not be world readable");
        }
    }

    #[test]
    fn a_broken_cache_document_is_reported_as_invalid() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let track = TrackId::new();
        let path = cache_path(directory.path(), track);
        std::fs::write(&path, "{not json").expect("write");

        let error = load(directory.path(), track).expect_err("must fail");
        assert!(matches!(error, LyricsError::InvalidCache { .. }));
    }

    #[test]
    fn a_document_of_another_version_is_not_read() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let track = TrackId::new();
        let path = cache_path(directory.path(), track);
        std::fs::write(
            &path,
            format!("{{\"version\":99,\"track_id\":\"{track}\",\"lines\":[]}}"),
        )
        .expect("write");

        let error = load(directory.path(), track).expect_err("must fail");
        assert!(matches!(error, LyricsError::InvalidCache { .. }));
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_refused_on_read_and_on_write() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let track = TrackId::new();
        let target = directory.path().join("target.json");
        let link = cache_path(directory.path(), track);
        std::fs::write(&target, "{}").expect("write the target");
        std::os::unix::fs::symlink(&target, &link).expect("create the symbolic link");

        assert!(matches!(
            load(directory.path(), track).expect_err("must refuse"),
            LyricsError::SymlinkRefused { .. }
        ));
        assert!(matches!(
            store(directory.path(), &sample_lyrics(track)).expect_err("must refuse"),
            LyricsError::SymlinkRefused { .. }
        ));
        assert_eq!(std::fs::read_to_string(&target).expect("read"), "{}");
    }
}
