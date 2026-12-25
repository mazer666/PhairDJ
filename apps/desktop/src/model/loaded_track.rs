// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! model/loaded_track.rs — the hand-over of a track of the library to
//! the studio.
//!
//! Every way a track reaches a deck carries the same numbers: the
//! buttons of a row, the double click on a row and the file that is
//! dropped onto the studio.  The hand-over therefore lives in one
//! place.

use std::path::PathBuf;

use phairdj_library::Track;

use super::{track_artist, track_title};
use crate::dj::{LoadedTrack, LoudnessMeasurement};

/// The track of the library as the studio takes it.
pub fn loaded_track(track: &Track) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from(track.path.clone()),
        title: track_title(track),
        artist: track_artist(track),
        bpm: track.bpm,
        key: track.key.clone(),
        track_id: Some(track.id),
        content_hash: track.content_hash.clone(),
        loudness: LoudnessMeasurement::new(
            track.loudness_lufs,
            track.peak_dbfs,
            track.true_peak_dbfs,
        ),
    }
}
