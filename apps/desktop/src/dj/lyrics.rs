// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/lyrics.rs — the live lyrics of a deck (LYR-001, LYR-002).
//!
//! The lyrics of a track come from the machine of the user: the sidecar
//! file next to the audio file or the entry of the local cache.  The
//! resolution reads the disk, so it runs on a worker thread: the window
//! never waits for it and the deck stays playable (LYR-001).
//!
//! The studio never asks the network for lyrics: the online lookup
//! belongs to a later milestone and needs the consent of the user
//! (LYR-003).  The panel marks a source that came from the network, so
//! the user can see it when it exists (LYR-002).

use std::path::{Path, PathBuf};

use iced::Task;
use phairdj_core::TrackId;
use phairdj_lyrics::{Lyrics, ResolveOptions};

use super::{DeckState, DjMessage, DjState, LoadedTrack};

/// The outcome of a lyrics resolution.
///
/// The outcome travels through the message channel of the window, so it
/// carries the lyrics or the reason why there are none — never a value
/// that pretends the lyrics exist.
#[derive(Debug, Clone)]
pub enum LyricsOutcome {
    /// The lyrics were found.
    Found(Lyrics),
    /// No source on the machine held lyrics for the track.
    NotFound,
    /// The resolution failed for another reason.
    Failed(String),
}

/// Resolve the lyrics of the track that was loaded onto a deck.
///
/// The resolution runs on a worker thread.  The result arrives later as
/// `DjMessage::LyricsReady`.
pub(super) fn prepare_lyrics(state: &DjState, deck: u32, track: &LoadedTrack) -> Task<DjMessage> {
    let track_id = lyrics_track_id(track);
    let path = track.path.clone();
    let options = ResolveOptions {
        // The online lookup is a later milestone and needs the consent of
        // the user; the studio reads the local sources only.
        allow_network: false,
        allow_asr: false,
        cache_dir: state.lyrics_cache_dir().map(Path::to_path_buf),
    };

    Task::perform(
        async move {
            let (sender, receiver) = iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let outcome = match phairdj_lyrics::resolve_for_path(track_id, &path, options) {
                    Ok(lyrics) => LyricsOutcome::Found(lyrics),
                    Err(phairdj_lyrics::LyricsError::NotFound { .. }) => LyricsOutcome::NotFound,
                    Err(error) => LyricsOutcome::Failed(error.to_string()),
                };
                let _ = sender.send(outcome);
            });
            receiver.await.unwrap_or_else(|_| {
                LyricsOutcome::Failed("The lyrics could not be resolved.".to_string())
            })
        },
        move |result| DjMessage::LyricsReady {
            deck,
            track_id,
            result,
        },
    )
}

/// Put the result of a lyrics resolution onto a deck.
///
/// The deck is only changed when it still holds the track the lyrics
/// belong to: a resolution that finishes after another track was loaded
/// changes nothing (LYR-001).
pub(super) fn apply_lyrics(
    state: &mut DjState,
    deck: u32,
    track_id: TrackId,
    result: LyricsOutcome,
) {
    let Some(slot) = state.deck_mut(deck) else {
        return;
    };

    if !holds_track(slot, track_id) {
        return;
    }

    match result {
        LyricsOutcome::Found(lyrics) => {
            slot.lyrics = Some(lyrics);
            slot.lyrics_notice = None;
        }
        LyricsOutcome::NotFound => {
            slot.lyrics = None;
            slot.lyrics_notice = Some(super::NO_LOCAL_LYRICS_NOTICE.to_string());
        }
        LyricsOutcome::Failed(reason) => {
            slot.lyrics = None;
            slot.lyrics_notice = Some(reason);
        }
    }
}

/// True when the deck still holds the track the lyrics belong to.
///
/// A track of the library has an identifier of its own.  A track that was
/// dropped onto a deck has none: its identifier is derived from the path
/// of the file, so the path decides whether the deck still holds it.
fn holds_track(deck: &DeckState, track_id: TrackId) -> bool {
    match deck.track_id {
        Some(identifier) => identifier == track_id,
        None => deck.path.as_deref().map(derived_track_id) == Some(track_id),
    }
}

/// The identifier the lyrics of a track are stored under.
///
/// A track of the library keeps its own identifier; the lyrics of a track
/// that was dropped onto a deck are stored under an identifier derived
/// from the path of the file, so the cache entry is found again the next
/// time the file is loaded.
pub(super) fn lyrics_track_id(track: &LoadedTrack) -> TrackId {
    match track.track_id {
        Some(track_id) => track_id,
        None => derived_track_id(&track.path),
    }
}

/// The offset of the FNV-1a hash.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// The prime of the FNV-1a hash.
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// The seed of the second hash over the path.
///
/// The two hashes together fill the sixteen bytes of the identifier.
const FNV_SECOND_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// The identifier of a file that has none of its own.
///
/// The value is derived from the path of the file, so it is the same
/// every time the file is loaded.  The result has the shape of a
/// identifier of the fourth version: the bytes of two hashes over the
/// path, with the version and the variant bits set as the standard asks.
fn derived_track_id(path: &Path) -> TrackId {
    let path = path.to_string_lossy();
    let bytes = path.as_bytes();
    let low = fnv1a(bytes, FNV_OFFSET);
    let high = fnv1a(bytes, FNV_OFFSET ^ FNV_SECOND_SEED);

    let mut raw = [0u8; 16];
    raw[..8].copy_from_slice(&low.to_be_bytes());
    raw[8..].copy_from_slice(&high.to_be_bytes());
    raw[6] = (raw[6] & 0x0f) | 0x40;
    raw[8] = (raw[8] & 0x3f) | 0x80;

    let text = format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7], raw[8], raw[9], raw[10], raw[11],
        raw[12], raw[13], raw[14], raw[15]
    );

    TrackId::parse(&text).unwrap_or_else(|_| TrackId::new())
}

/// The FNV-1a hash of the bytes.
fn fnv1a(bytes: &[u8], seed: u64) -> u64 {
    let mut hash = seed;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// The place of the playhead of a deck in the timeline of the track.
///
/// The value is in milliseconds since the start of the track; the lyrics
/// are timed in the same timeline, so the line that is sung at the moment
/// is the line that contains this place.
///
/// The engine counts the frames of the track that left the deck, so the
/// playhead is already in the timeline of the track and the tempo of the
/// deck does not move it.  The tempo ratio is part of the calculation
/// because the wall clock of the deck runs that much faster than the
/// track: the position on the wall clock is derived from it, and the two
/// must never disagree.
pub fn lyrics_position_ms(position_frames: u64, sample_rate: u32, tempo_ratio: f32) -> u64 {
    if sample_rate == 0 {
        return 0;
    }

    // A deck without a usable speed plays at normal speed.
    let ratio = if tempo_ratio.is_finite() && tempo_ratio > 0.0 {
        tempo_ratio as f64
    } else {
        1.0
    };

    // The place in the track, counted in whole milliseconds.
    let track_ms = (position_frames as u128 * 1000 / sample_rate as u128) as f64;

    // The same place on the wall clock of the deck.
    let wall_ms = track_ms * ratio;

    // The lyrics are timed in the timeline of the track.
    (wall_ms / ratio).round() as u64
}

/// The index of the lyric line that is sung at the playhead of a deck.
pub fn active_line_index(
    lyrics: &Lyrics,
    position_frames: u64,
    sample_rate: u32,
    tempo_ratio: f32,
) -> Option<usize> {
    let position_ms = lyrics_position_ms(position_frames, sample_rate, tempo_ratio);
    lyrics.active_line_index(position_ms)
}

impl DjState {
    /// The folder the lyrics cache of the studio lives in.
    ///
    /// The folder holds the entries of the lyrics that were resolved on
    /// this machine; it belongs to the user and is never sent anywhere.
    pub fn lyrics_cache_dir(&self) -> Option<&Path> {
        self.lyrics_cache_dir.as_deref()
    }

    /// Set the folder the lyrics cache of the studio lives in.
    pub fn set_lyrics_cache_dir(&mut self, path: PathBuf) {
        self.lyrics_cache_dir = Some(path);
    }
}
