// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/loaded_track.rs — the track that is loaded into a deck.
//!
//! The track is the hand-over between the panels and the studio: the
//! panels know a track of the library and hand it to the studio, which
//! loads it onto a deck.  Everything the studio needs to play the track
//! is in this one struct.

use std::path::PathBuf;

use phairdj_core::TrackId;

use super::loudness::LoudnessMeasurement;

/// A track that is loaded into a deck.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedTrack {
    /// The file the engine reads.
    pub path: PathBuf,
    /// The title shown on the deck.
    pub title: String,
    /// The artist shown on the deck.
    pub artist: String,
    /// The tempo of the track, when the library knows it.
    pub bpm: Option<f32>,
    /// The key of the track, when the library knows it.
    ///
    /// The key is the text of the library: a standard key ("Am") or a
    /// code of the Camelot wheel ("8A").  The Camelot wheel reads it
    /// (see the `camelot` module).
    pub key: Option<String>,
    /// The library track, when the track comes from the library.
    ///
    /// The identifier is what the beatgrid of the track is stored
    /// under; a track without an identifier has no beatgrid in the
    /// database.
    pub track_id: Option<TrackId>,
    /// The hash of the file content.
    ///
    /// The hash tells the studio whether the stored beatgrid still
    /// belongs to the file that is on the deck.
    pub content_hash: Option<String>,
    /// The loudness of the track, when it was measured.
    ///
    /// The measurement is what the auto gain works with: a track
    /// without one keeps the trim of the deck.
    pub loudness: LoudnessMeasurement,
}
