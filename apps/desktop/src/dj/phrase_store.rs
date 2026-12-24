// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/phrase_store.rs — the phrases of a track in the library (BPM-004).
//!
//! The studio measures the phrases of a track from its beatgrid and its
//! waveform and writes them into the library (BPM-004.2).  A track that
//! is loaded again gets the phrases the library already holds, so the
//! pills of the phrase strip are there before the waveform of the track
//! arrives — the user does not wait for a measurement he already has.
//!
//! The measurement of the track is the truth: as soon as the waveform
//! arrives, the phrases are measured again and the stored ones are
//! replaced by the fresh ones.

use std::path::Path;

use phairdj_core::TrackId;
use phairdj_library::{Library, StoredPhrase};

use super::{DjState, LoadedTrack, PhraseMarker};

// ---------------------------------------------------------------------------
// Storing the phrases
// ---------------------------------------------------------------------------

/// Store the phrases of a deck in the library.
///
/// The phrases of the track are replaced as a whole: the library never
/// keeps the phrases of two measurements of the same track.
///
/// A deck without a track of the library has nothing to store, and a
/// studio without a library keeps its measurement for itself.
pub(super) fn persist_phrases(state: &mut DjState, deck: u32) {
    let Some(track_id) = state.deck(deck).track_id else {
        return;
    };
    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return;
    };

    let markers = state.phrases(deck).to_vec();
    if markers.is_empty() {
        // A track that was measured and has no section keeps the phrases
        // it had: the studio never destroys a measurement of the user
        // because a measurement came back empty.
        return;
    }

    let phrases: Vec<StoredPhrase> = markers
        .iter()
        .enumerate()
        .map(|(index, marker)| stored_of(track_id, index as u32, marker))
        .collect();

    let stored =
        Library::open(&library_path).and_then(|library| library.set_phrases(track_id, &phrases));

    if let Err(error) = stored {
        state.errors.push(format!(
            "The phrases of the track could not be stored ({error})."
        ));
    }
}

// ---------------------------------------------------------------------------
// Reading the phrases
// ---------------------------------------------------------------------------

/// Fill a deck with the phrases the library already holds.
///
/// The phrases are read when a track is loaded onto a deck: the pills of
/// the phrase strip are there at once, without waiting for the waveform
/// of the track.
///
/// A track the library does not know, or a studio without a library, has
/// no stored phrases: the deck waits for its own measurement.
pub(super) fn rehydrate_phrases(state: &mut DjState, deck: u32, track: &LoadedTrack) {
    let Some(track_id) = track.track_id else {
        return;
    };
    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return;
    };

    let stored = match Library::open(&library_path)
        .and_then(|library| library.phrases_for_track(track_id))
    {
        Ok(stored) => stored,
        Err(error) => {
            state.errors.push(format!(
                "The phrases of the track could not be read ({error})."
            ));
            return;
        }
    };

    if stored.is_empty() {
        return;
    }

    let markers: Vec<PhraseMarker> = stored.iter().map(marker_of).collect();

    if let Some(slot) = state.phrase_slot_mut(deck) {
        *slot = markers;
    }
}

// ---------------------------------------------------------------------------
// The two forms of a phrase
// ---------------------------------------------------------------------------

/// The stored form of a marker of the deck.
fn stored_of(track_id: TrackId, position_index: u32, marker: &PhraseMarker) -> StoredPhrase {
    StoredPhrase {
        track_id,
        position_index,
        kind: marker.kind,
        label: marker.label.clone(),
        start_seconds: marker.start_seconds,
        end_seconds: marker.end_seconds,
        start_frame: marker.start_frame,
        confidence: marker.confidence,
    }
}

/// The form of a stored phrase on the deck.
fn marker_of(stored: &StoredPhrase) -> PhraseMarker {
    PhraseMarker {
        kind: stored.kind,
        label: stored.label.clone(),
        start_seconds: stored.start_seconds,
        end_seconds: stored.end_seconds,
        start_frame: stored.start_frame,
        confidence: stored.confidence,
    }
}
