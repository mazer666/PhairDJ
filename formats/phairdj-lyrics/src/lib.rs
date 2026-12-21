// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-lyrics — Lyrics discovery, synchronization, and alignment.
//!
//! This crate implements the lyrics resolution chain:
//! 1. Embedded tags (ID3v2 USLT, etc.)
//! 2. Sidecar .lrc files
//! 3. Local cache
//! 4. Online lookup (LRCLib)
//! 5. Local Whisper alignment (on vocals stem)

use phairdj_core::{Result, TrackId};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LyricsSource {
    Tag,
    Sidecar,
    Cache,
    Network,
    Whisper,
    Mixed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lyrics {
    pub track_id: TrackId,
    pub source: LyricsSource,
    pub lines: Vec<LyricLine>,
}

/// Options for the lyrics resolver.
#[derive(Debug, Clone, Default)]
pub struct ResolveOptions {
    pub allow_network: bool,
    pub allow_asr: bool,
}

/// Resolve lyrics for a given track using the priority chain.
pub async fn resolve(track: TrackId, _options: ResolveOptions) -> Result<Lyrics> {
    // Phase 2 implementation will check tags and sidecars first.
    Err(phairdj_core::Error::other(format!(
        "Lyrics not found for track {}",
        track
    )))
}

/// Export lyrics to an LRC file.
pub fn export_lrc(_lyrics: &Lyrics, _dest: &Path) -> Result<()> {
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};

    /// Minimal executor for futures that never park.
    ///
    /// The lyrics crate has no async runtime dependency, and the resolver
    /// returns without awaiting, so a no-op waker is enough to drive it.
    fn block_on<F: Future>(future: F) -> F::Output {
        struct NoopWaker;

        impl Wake for NoopWaker {
            fn wake(self: Arc<Self>) {}
        }

        let waker = Waker::from(Arc::new(NoopWaker));
        let mut context = Context::from_waker(&waker);
        let mut future = std::pin::pin!(future);
        loop {
            match future.as_mut().poll(&mut context) {
                Poll::Ready(value) => return value,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    /// A lyrics object with a single line.
    fn sample_lyrics() -> Lyrics {
        Lyrics {
            track_id: TrackId::new(),
            source: LyricsSource::Sidecar,
            lines: vec![LyricLine {
                start_ms: 1_000,
                end_ms: 3_500,
                text: "Hello world".into(),
            }],
        }
    }

    #[test]
    fn resolve_reports_that_no_lyrics_were_found() {
        let track = TrackId::new();
        let err = block_on(resolve(track, ResolveOptions::default())).expect_err("must fail");
        let message = err.to_string();
        assert!(
            message.contains("Lyrics not found"),
            "unexpected error: {message}"
        );
        assert!(
            message.contains(&track.to_string()),
            "the error must name the track: {message}"
        );
    }

    #[test]
    fn resolve_ignores_the_network_option_when_nothing_is_available() {
        let options = ResolveOptions {
            allow_network: true,
            allow_asr: true,
        };
        let err = block_on(resolve(TrackId::new(), options)).expect_err("must fail");
        assert!(err.to_string().contains("Lyrics not found"));
    }

    #[test]
    fn a_lyric_line_keeps_its_time_span_and_text() {
        let line = &sample_lyrics().lines[0];
        assert_eq!(line.start_ms, 1_000);
        assert_eq!(line.end_ms, 3_500);
        assert_eq!(line.text, "Hello world");
    }

    #[test]
    fn the_lyrics_source_is_kept_next_to_the_lines() {
        let lyrics = sample_lyrics();
        assert_eq!(lyrics.source, LyricsSource::Sidecar);
        assert_eq!(lyrics.lines.len(), 1);
        assert!(!lyrics.track_id.to_string().is_empty());
    }

    #[test]
    fn every_lyrics_source_is_distinct() {
        let sources = [
            LyricsSource::Tag,
            LyricsSource::Sidecar,
            LyricsSource::Cache,
            LyricsSource::Network,
            LyricsSource::Whisper,
            LyricsSource::Mixed,
        ];
        for (index, source) in sources.iter().enumerate() {
            for other in sources.iter().skip(index + 1) {
                assert_ne!(source, other, "sources must be distinguishable");
            }
        }
    }

    #[test]
    fn export_lrc_succeeds_while_the_writer_is_a_placeholder() {
        // The LRC writer is a Phase 2 feature.  The current implementation
        // succeeds without writing a file — the test pins that behaviour so
        // the change becomes visible.
        let lyrics = sample_lyrics();
        let dest = std::env::temp_dir().join(format!("phairdj-lyrics-{}.lrc", lyrics.track_id));
        export_lrc(&lyrics, &dest).expect("export_lrc");
        assert!(!dest.exists(), "the placeholder must not write a file");
    }
}
