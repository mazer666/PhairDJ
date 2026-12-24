// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-lyrics — Lyrics discovery, synchronization, and alignment.
//!
//! This crate resolves the lyrics of a track from the local sources and
//! keeps them in the local cache:
//!
//! 1. the sidecar `.lrc` file next to the audio file,
//! 2. the sidecar `.txt` file next to the audio file,
//! 3. the entry of the track in the local cache.
//!
//! The online lookup and the local forced alignment are later steps of the
//! chain (LYR-003, LYR-005).  They belong to the application layer, they
//! need the consent of the user, and this crate never performs a network
//! request on its own.
//!
//! The LRC format is parsed in [`lrc`], the cache lives in [`cache`], the
//! resolver in [`resolve`], and the rules for reading and writing user data
//! in [`storage`].

use std::path::{Path, PathBuf};

use phairdj_core::TrackId;
use serde::{Deserialize, Serialize};

pub mod cache;
pub mod lrc;
pub mod resolve;
pub mod storage;

pub use resolve::resolve_for_path;

/// The result of an operation of this crate.
pub type Result<T> = std::result::Result<T, LyricsError>;

/// Every error the lyrics resolver can produce.
#[derive(Debug, thiserror::Error)]
pub enum LyricsError {
    /// No source held lyrics for the track.
    #[error("lyrics not found for track {track}: {reason}")]
    NotFound {
        /// The track that was looked for.
        track: TrackId,
        /// What was checked and what was missing.
        reason: String,
    },

    /// A symbolic link was found in the place of a data file.
    #[error("{path} is a symbolic link; refusing to use it")]
    SymlinkRefused {
        /// The path that was refused.
        path: String,
    },

    /// A cache document could not be read.
    #[error("the lyrics cache is not readable: {reason}")]
    InvalidCache {
        /// What was wrong with the document.
        reason: String,
    },

    /// A file could not be read or written.
    #[error("I/O error at {path}: {source}")]
    Io {
        /// The path the operation was about.
        path: String,
        /// The error of the operating system.
        #[source]
        source: std::io::Error,
    },

    /// An error of the core crate.
    #[error("{0}")]
    Core(String),
}

impl From<LyricsError> for phairdj_core::Error {
    fn from(error: LyricsError) -> Self {
        phairdj_core::Error::other(error.to_string())
    }
}

/// Where a lyric set comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LyricsSource {
    /// The lyrics are embedded in the metadata of the audio file.
    Tag,
    /// The lyrics are in a sidecar file next to the audio file.
    Sidecar,
    /// The lyrics are in the local cache.
    Cache,
    /// The lyrics were fetched from the network.
    Network,
    /// The lyrics were produced by the local transcription.
    Whisper,
    /// The lyrics come from more than one source.
    Mixed,
}

impl LyricsSource {
    /// The name of the source as the interface shows it (LYR-002).
    pub fn label(self) -> &'static str {
        match self {
            Self::Tag => "embedded tag",
            Self::Sidecar => "sidecar file",
            Self::Cache => "cache",
            Self::Network => "network",
            Self::Whisper => "local transcription",
            Self::Mixed => "mixed sources",
        }
    }

    /// Whether the source was reached through a network request.
    ///
    /// The interface marks such a source in text, not only by colour
    /// (LYR-002 criterion 2).
    pub fn involved_network(self) -> bool {
        matches!(self, Self::Network | Self::Mixed)
    }
}

/// One timed line of lyrics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    /// The start of the line, in milliseconds since the start of the track.
    pub start_ms: u64,
    /// The end of the line, in milliseconds since the start of the track.
    ///
    /// A plain-text line has no time information; its end is zero.
    pub end_ms: u64,
    /// The text of the line.
    pub text: String,
}

/// A lyric set of one track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    /// The track the lyrics belong to.
    pub track_id: TrackId,
    /// Where the lyrics come from.
    pub source: LyricsSource,
    /// The timed lines, sorted by their start time.
    pub lines: Vec<LyricLine>,
}

impl Lyrics {
    /// Build a lyric set and sort its lines by their start time.
    ///
    /// The spans of the lines are kept as they are given: the parser of the
    /// LRC format computes them, and a plain-text line has no span at all.
    pub fn new(track_id: TrackId, source: LyricsSource, mut lines: Vec<LyricLine>) -> Self {
        lines.sort_by_key(|line| line.start_ms);
        Self {
            track_id,
            source,
            lines,
        }
    }

    /// The index of the line that is active at the given position.
    ///
    /// A line is active while the position is inside its span, that is from
    /// its start up to — but not including — its end.  In a gap between two
    /// lines there is no active line, and a plain-text lyric set has no
    /// active line at all, because it carries no time information.
    pub fn active_line_index(&self, position_ms: u64) -> Option<usize> {
        let mut candidate: Option<usize> = None;

        for (index, line) in self.lines.iter().enumerate() {
            if line.start_ms > position_ms {
                continue;
            }
            let closer = match candidate {
                None => true,
                Some(current) => line.start_ms >= self.lines[current].start_ms,
            };
            if closer {
                candidate = Some(index);
            }
        }

        let index = candidate?;
        if self.lines[index].end_ms > position_ms {
            Some(index)
        } else {
            None
        }
    }

    /// The text of the line that is active at the given position.
    pub fn active_line(&self, position_ms: u64) -> Option<&LyricLine> {
        self.active_line_index(position_ms)
            .map(|index| &self.lines[index])
    }
}

/// Options for the lyrics resolver.
#[derive(Debug, Clone, Default)]
pub struct ResolveOptions {
    /// Whether the application allows an online lookup.
    ///
    /// The resolver itself never performs a network request; the flag only
    /// changes the message of the error that reports that no source holds
    /// lyrics.
    pub allow_network: bool,
    /// Whether the application allows a local transcription.
    ///
    /// The transcription belongs to the stem engine and is not part of this
    /// crate.
    pub allow_asr: bool,
    /// The directory the cache is kept in.
    ///
    /// Without a directory the cache root of the application settings is
    /// used, so that there is one place that decides where the data of the
    /// application lives.
    pub cache_dir: Option<PathBuf>,
}

/// Export lyrics to an LRC file.
///
/// The document is written atomically and with mode 0600, and a symbolic
/// link in the place of the file is refused (SEC-004).
pub fn export_lrc(lyrics: &Lyrics, dest: &Path) -> Result<()> {
    let document = lrc::format(&lyrics.lines);
    storage::write_private_atomic(dest, &document)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// A lyric set with three timed lines.
    fn sample_lyrics() -> Lyrics {
        Lyrics::new(
            TrackId::new(),
            LyricsSource::Sidecar,
            vec![
                LyricLine {
                    start_ms: 1_000,
                    end_ms: 3_500,
                    text: "First".into(),
                },
                LyricLine {
                    start_ms: 3_500,
                    end_ms: 6_000,
                    text: "Second".into(),
                },
                LyricLine {
                    start_ms: 6_000,
                    end_ms: 9_000,
                    text: "Third".into(),
                },
            ],
        )
    }

    #[test]
    fn the_line_that_contains_the_position_is_active() {
        let lyrics = sample_lyrics();
        assert_eq!(lyrics.active_line_index(1_000), Some(0));
        assert_eq!(lyrics.active_line_index(3_499), Some(0));
        assert_eq!(lyrics.active_line_index(3_500), Some(1));
        assert_eq!(lyrics.active_line_index(8_999), Some(2));
    }

    #[test]
    fn there_is_no_active_line_before_the_first_one() {
        let lyrics = sample_lyrics();
        assert_eq!(lyrics.active_line_index(0), None);
        assert_eq!(lyrics.active_line_index(999), None);
    }

    #[test]
    fn there_is_no_active_line_after_the_last_one() {
        let lyrics = sample_lyrics();
        assert_eq!(lyrics.active_line_index(9_000), None);
        assert_eq!(lyrics.active_line_index(60_000), None);
    }

    #[test]
    fn there_is_no_active_line_in_a_gap_between_two_lines() {
        let lyrics = Lyrics::new(
            TrackId::new(),
            LyricsSource::Sidecar,
            vec![
                LyricLine {
                    start_ms: 1_000,
                    end_ms: 2_000,
                    text: "First".into(),
                },
                LyricLine {
                    start_ms: 5_000,
                    end_ms: 6_000,
                    text: "Second".into(),
                },
            ],
        );
        assert_eq!(lyrics.active_line_index(2_000), None);
        assert_eq!(lyrics.active_line_index(4_999), None);
        assert_eq!(lyrics.active_line_index(5_000), Some(1));
    }

    #[test]
    fn a_plain_text_lyric_set_has_no_active_line() {
        let lyrics = Lyrics::new(
            TrackId::new(),
            LyricsSource::Sidecar,
            vec![LyricLine {
                start_ms: 0,
                end_ms: 0,
                text: "First".into(),
            }],
        );
        assert_eq!(lyrics.active_line_index(0), None);
        assert_eq!(lyrics.active_line_index(5_000), None);
    }

    #[test]
    fn the_active_line_carries_its_text() {
        let lyrics = sample_lyrics();
        let active = lyrics.active_line(4_000).expect("an active line");
        assert_eq!(active.text, "Second");
    }

    #[test]
    fn the_lines_are_sorted_by_their_start_time() {
        let lyrics = Lyrics::new(
            TrackId::new(),
            LyricsSource::Sidecar,
            vec![
                LyricLine {
                    start_ms: 5_000,
                    end_ms: 6_000,
                    text: "Second".into(),
                },
                LyricLine {
                    start_ms: 1_000,
                    end_ms: 2_000,
                    text: "First".into(),
                },
            ],
        );
        assert_eq!(lyrics.lines[0].text, "First");
        assert_eq!(lyrics.active_line_index(1_500), Some(0));
    }

    #[test]
    fn every_source_has_a_label_and_a_network_mark() {
        let sources = [
            LyricsSource::Tag,
            LyricsSource::Sidecar,
            LyricsSource::Cache,
            LyricsSource::Network,
            LyricsSource::Whisper,
            LyricsSource::Mixed,
        ];
        for source in sources {
            assert!(!source.label().is_empty());
        }
        assert!(LyricsSource::Network.involved_network());
        assert!(LyricsSource::Mixed.involved_network());
        assert!(!LyricsSource::Cache.involved_network());
        assert!(!LyricsSource::Sidecar.involved_network());
        assert!(!LyricsSource::Tag.involved_network());
        assert!(!LyricsSource::Whisper.involved_network());
    }

    #[test]
    fn an_exported_document_is_read_back_as_the_same_lines() {
        let lyrics = sample_lyrics();
        let directory = tempfile::tempdir().expect("a temporary directory");
        let dest = directory.path().join("export.lrc");

        export_lrc(&lyrics, &dest).expect("export");

        let text = std::fs::read_to_string(&dest).expect("read");
        assert_eq!(text, "[00:01.00]First\n[00:03.50]Second\n[00:06.00]Third\n");

        let parsed = lrc::parse(&text).expect("parse");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].text, "First");
        assert_eq!(parsed[2].start_ms, 6_000);
    }

    #[test]
    fn an_exported_file_is_private_to_the_owner() {
        let lyrics = sample_lyrics();
        let directory = tempfile::tempdir().expect("a temporary directory");
        let dest = directory.path().join("export.lrc");

        export_lrc(&lyrics, &dest).expect("export");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dest)
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "the export must not be world readable");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_export_never_writes_through_a_symbolic_link() {
        let lyrics = sample_lyrics();
        let directory = tempfile::tempdir().expect("a temporary directory");
        let target = directory.path().join("target.lrc");
        let link = directory.path().join("export.lrc");
        std::fs::write(&target, "original").expect("write the target");
        std::os::unix::fs::symlink(&target, &link).expect("create the symbolic link");

        let error = export_lrc(&lyrics, &link).expect_err("must refuse");
        assert!(matches!(error, LyricsError::SymlinkRefused { .. }));
        assert_eq!(std::fs::read_to_string(&target).expect("read"), "original");
    }

    #[test]
    fn an_export_replaces_an_existing_file() {
        let lyrics = sample_lyrics();
        let directory = tempfile::tempdir().expect("a temporary directory");
        let dest = directory.path().join("export.lrc");
        std::fs::write(&dest, "stale content").expect("write");

        export_lrc(&lyrics, &dest).expect("export");

        let text = std::fs::read_to_string(&dest).expect("read");
        assert!(!text.contains("stale"), "the old content must be gone");
        assert!(text.contains("First"), "{text}");
    }
}
