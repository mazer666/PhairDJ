// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The local lyrics resolver (LYR-001).
//!
//! The resolver looks for the lyrics of a track on the machine, in the
//! order the requirement names:
//!
//! 1. the sidecar file `<track stem>.lrc` next to the audio file,
//! 2. the sidecar file `<track stem>.txt` next to the audio file,
//! 3. the entry of the track in the local cache.
//!
//! The first source that exists wins.  The resolver never performs a
//! network request: the online lookup belongs to the application layer and
//! needs the consent of the user (LYR-003, LYR-004).
//!
//! A source that is a symbolic link is refused, on reading as well as on
//! writing (SEC-004 criterion 3).

use std::path::{Path, PathBuf};

use phairdj_core::TrackId;
use tracing::debug;

use crate::{cache, lrc, storage, Lyrics, LyricsError, LyricsSource, ResolveOptions, Result};

/// The extension of the timed sidecar file.
const LRC_EXTENSION: &str = "lrc";

/// The extension of the plain-text sidecar file.
const TXT_EXTENSION: &str = "txt";

/// Resolve the lyrics of a track from the local sources.
///
/// The sidecar files are looked for next to the audio file, the cache in
/// the cache directory of the application.  A resolved lyric set is written
/// into the cache, so that a later resolution of the same track can serve
/// it from there (LYR-001 criterion 2).
///
/// When no source holds lyrics, the error names the track and the sources
/// that were checked.
///
/// The resolver reads small files from the local disk.  The application
/// layer runs it off the interface thread, so that the deck stays playable
/// while a resolution is in progress (LYR-001 criterion 4).
pub fn resolve_for_path(
    track: TrackId,
    audio_path: &Path,
    options: ResolveOptions,
) -> Result<Lyrics> {
    if let Some(lyrics) = resolve_from_sidecar(track, audio_path)? {
        let cache_dir = cache_dir(&options)?;
        cache::store(&cache_dir, &lyrics)?;
        debug!(
            track = %track,
            source = ?lyrics.source,
            lines = lyrics.lines.len(),
            "lyrics resolved from a sidecar file"
        );
        return Ok(lyrics);
    }

    let cache_dir = cache_dir(&options)?;
    if let Some(lyrics) = cache::load(&cache_dir, track)? {
        debug!(
            track = %track,
            source = ?lyrics.source,
            lines = lyrics.lines.len(),
            "lyrics resolved from the cache"
        );
        return Ok(lyrics);
    }

    Err(LyricsError::NotFound {
        track,
        reason: not_found_reason(&options),
    })
}

/// The path of a sidecar file that belongs to an audio file.
///
/// The sidecar has the stem of the audio file and its own extension, so
/// `song.mp3` is accompanied by `song.lrc` or `song.txt`.
pub fn sidecar_path(audio_path: &Path, extension: &str) -> PathBuf {
    audio_path.with_extension(extension)
}

/// Read the lyrics of a track from the sidecar files.
///
/// The timed sidecar wins over the plain-text one.  A sidecar that exists
/// but holds no timed line counts as no source at all, so that an empty
/// file does not hide a cache entry.
fn resolve_from_sidecar(track: TrackId, audio_path: &Path) -> Result<Option<Lyrics>> {
    let lrc_path = sidecar_path(audio_path, LRC_EXTENSION);
    if let Some(text) = storage::read_text(&lrc_path)? {
        let lines = lrc::parse(&text)?;
        if !lines.is_empty() {
            return Ok(Some(Lyrics::new(track, LyricsSource::Sidecar, lines)));
        }
    }

    let txt_path = sidecar_path(audio_path, TXT_EXTENSION);
    if let Some(text) = storage::read_text(&txt_path)? {
        let lines = lrc::parse_plain_text(&text);
        if !lines.is_empty() {
            return Ok(Some(Lyrics::new(track, LyricsSource::Sidecar, lines)));
        }
    }

    Ok(None)
}

/// The directory the cache is kept in.
///
/// The caller may name a directory; otherwise the cache root of the
/// application settings is used, so that there is one place that decides
/// where the data of the application lives.
fn cache_dir(options: &ResolveOptions) -> Result<PathBuf> {
    match &options.cache_dir {
        Some(directory) => Ok(directory.clone()),
        None => phairdj_core::config::diagnostics::library_cache_root()
            .map_err(|error| storage::map_core_error(error, Path::new("cache root"))),
    }
}

/// The reason that is reported when no source holds lyrics.
fn not_found_reason(options: &ResolveOptions) -> String {
    let checked = "no sidecar .lrc, no sidecar .txt and no cache entry were found";
    if options.allow_network {
        format!(
            "{checked}; the online lookup is enabled, but this resolver works on local \
             sources only and issued no network request"
        )
    } else {
        format!("{checked}; the online lookup is disabled")
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory with an audio file and an empty cache directory.
    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let audio_path = directory.path().join("song.mp3");
        std::fs::write(&audio_path, b"not really audio").expect("write the audio file");
        let cache_dir = directory.path().join("cache");
        (directory, audio_path, cache_dir)
    }

    /// The options of a test: the cache directory is named, nothing else.
    fn options(cache_dir: &Path) -> ResolveOptions {
        ResolveOptions {
            allow_network: false,
            allow_asr: false,
            cache_dir: Some(cache_dir.to_path_buf()),
        }
    }

    #[test]
    fn a_timed_sidecar_is_resolved() {
        let (_directory, audio_path, cache_dir) = fixture();
        std::fs::write(
            sidecar_path(&audio_path, LRC_EXTENSION),
            "[00:10.00]First line\n[00:20.00]Second line\n",
        )
        .expect("write the sidecar");

        let track = TrackId::new();
        let lyrics = resolve_for_path(track, &audio_path, options(&cache_dir)).expect("resolve");

        assert_eq!(lyrics.source, LyricsSource::Sidecar);
        assert_eq!(lyrics.track_id, track);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].text, "First line");
        assert_eq!(lyrics.lines[0].start_ms, 10_000);
        assert_eq!(lyrics.lines[0].end_ms, 20_000);
    }

    #[test]
    fn a_plain_text_sidecar_is_resolved_without_a_time() {
        let (_directory, audio_path, cache_dir) = fixture();
        std::fs::write(
            sidecar_path(&audio_path, TXT_EXTENSION),
            "First line\nSecond line\n",
        )
        .expect("write the sidecar");

        let lyrics =
            resolve_for_path(TrackId::new(), &audio_path, options(&cache_dir)).expect("resolve");

        assert_eq!(lyrics.source, LyricsSource::Sidecar);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].start_ms, 0);
        assert_eq!(lyrics.lines[0].end_ms, 0);
        assert_eq!(lyrics.lines[1].text, "Second line");
    }

    #[test]
    fn the_timed_sidecar_wins_over_the_plain_text_one() {
        let (_directory, audio_path, cache_dir) = fixture();
        std::fs::write(
            sidecar_path(&audio_path, LRC_EXTENSION),
            "[00:10.00]Timed\n",
        )
        .expect("write the sidecar");
        std::fs::write(sidecar_path(&audio_path, TXT_EXTENSION), "Plain\n")
            .expect("write the sidecar");

        let lyrics =
            resolve_for_path(TrackId::new(), &audio_path, options(&cache_dir)).expect("resolve");

        assert_eq!(lyrics.lines.len(), 1);
        assert_eq!(lyrics.lines[0].text, "Timed");
    }

    #[test]
    fn a_resolved_track_is_found_in_the_cache_the_second_time() {
        let (_directory, audio_path, cache_dir) = fixture();
        std::fs::write(
            sidecar_path(&audio_path, LRC_EXTENSION),
            "[00:10.00]First line\n",
        )
        .expect("write the sidecar");
        let track = TrackId::new();

        resolve_for_path(track, &audio_path, options(&cache_dir)).expect("resolve");
        let cached = cache::load(&cache_dir, track)
            .expect("load")
            .expect("the cache entry must be there");
        assert_eq!(cached.source, LyricsSource::Cache);
        assert_eq!(cached.lines[0].text, "First line");
    }

    #[test]
    fn the_cache_serves_the_lyrics_when_the_sidecar_is_gone() {
        let (_directory, audio_path, cache_dir) = fixture();
        let sidecar = sidecar_path(&audio_path, LRC_EXTENSION);
        std::fs::write(&sidecar, "[00:10.00]First line\n").expect("write the sidecar");
        let track = TrackId::new();

        resolve_for_path(track, &audio_path, options(&cache_dir)).expect("resolve");
        std::fs::remove_file(&sidecar).expect("remove the sidecar");

        let lyrics = resolve_for_path(track, &audio_path, options(&cache_dir)).expect("resolve");
        assert_eq!(lyrics.source, LyricsSource::Cache);
        assert_eq!(lyrics.lines[0].text, "First line");
    }

    #[test]
    fn a_track_without_any_source_is_reported_as_not_found() {
        let (_directory, audio_path, cache_dir) = fixture();
        let track = TrackId::new();

        let error =
            resolve_for_path(track, &audio_path, options(&cache_dir)).expect_err("must fail");
        assert!(matches!(error, LyricsError::NotFound { .. }));

        let message = error.to_string();
        assert!(message.contains(&track.to_string()), "{message}");
        assert!(message.contains("no sidecar .lrc"), "{message}");
        assert!(
            message.contains("the online lookup is disabled"),
            "{message}"
        );
    }

    #[test]
    fn the_resolver_reports_that_no_network_request_was_made() {
        let (_directory, audio_path, cache_dir) = fixture();
        let options = ResolveOptions {
            allow_network: true,
            allow_asr: false,
            cache_dir: Some(cache_dir),
        };

        let error = resolve_for_path(TrackId::new(), &audio_path, options).expect_err("must fail");
        let message = error.to_string();
        assert!(message.contains("issued no network request"), "{message}");
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_as_a_sidecar_is_refused() {
        let (_directory, audio_path, cache_dir) = fixture();
        let target = audio_path.with_extension("real.lrc");
        let sidecar = sidecar_path(&audio_path, LRC_EXTENSION);
        std::fs::write(&target, "[00:10.00]First line\n").expect("write the sidecar");
        std::os::unix::fs::symlink(&target, &sidecar).expect("create the symbolic link");

        let error = resolve_for_path(TrackId::new(), &audio_path, options(&cache_dir))
            .expect_err("must fail");
        assert!(matches!(error, LyricsError::SymlinkRefused { .. }));
    }
}
