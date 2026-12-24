// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/hot_cue_store.rs — the hot cue points of a track in the library
//! (DECK-003).
//!
//! The eight cue points of a deck belong to the *track*, not to the
//! session: they are stored with the track in the library and read again
//! when the track is loaded onto a deck.  A track that is loaded a second
//! time therefore shows its cue points at once, and the engine gets them
//! back so the pads jump to the right place (DECK-003.3).
//!
//! The library is opened for the write, exactly as the phrases and the
//! waveform of a track are stored: a studio without a library keeps its
//! cue points for itself.

use std::path::Path;

use phairdj_library::Library;

use super::{deck_label, DjState, EngineCommand, LoadedTrack, HOT_CUE_SLOTS};

// ---------------------------------------------------------------------------
// Storing the hot cue points
// ---------------------------------------------------------------------------

/// Store the cue point of a hot cue pad in the library.
///
/// The cue point is stored when the pad is pressed, so that the track
/// keeps it when it is loaded again.
///
/// A deck without a track of the library has nothing to store, and a
/// studio without a library keeps its cue point for itself.
pub(super) fn persist_hot_cue(state: &mut DjState, deck: u32, slot: usize, frame: u64) {
    let Some(track_id) = state.deck(deck).track_id else {
        return;
    };
    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return;
    };
    if slot >= HOT_CUE_SLOTS {
        return;
    }

    let stored = Library::open(&library_path)
        .and_then(|library| library.set_hot_cue(track_id, slot as u8, frame, None));

    if let Err(error) = stored {
        state.errors.push(format!(
            "The hot cue of deck {} could not be stored ({error}).",
            deck_label(deck)
        ));
    }
}

/// Remove the cue point of a hot cue pad from the library.
///
/// The cue point is removed when the pad is cleared, so that the track
/// does not keep a cue point the user threw away.
pub(super) fn clear_stored_hot_cue(state: &mut DjState, deck: u32, slot: usize) {
    let Some(track_id) = state.deck(deck).track_id else {
        return;
    };
    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return;
    };
    if slot >= HOT_CUE_SLOTS {
        return;
    }

    let stored = Library::open(&library_path)
        .and_then(|library| library.clear_hot_cue(track_id, slot as u8));

    if let Err(error) = stored {
        state.errors.push(format!(
            "The hot cue of deck {} could not be removed ({error}).",
            deck_label(deck)
        ));
    }
}

// ---------------------------------------------------------------------------
// Reading the hot cue points
// ---------------------------------------------------------------------------

/// Fill a deck with the hot cue points the library already holds.
///
/// The cue points are read when a track is loaded onto a deck: the pads
/// show their cue points at once, without the user setting them again.
///
/// The engine gets the cue points as well, so that a pad jumps to the
/// frame that was stored and not only to the frame of the session.
///
/// A track the library does not know, or a studio without a library, has
/// no stored cue points: the pads of the deck stay empty.
pub(super) fn rehydrate_hot_cues(state: &mut DjState, deck: u32, track: &LoadedTrack) {
    let Some(track_id) = track.track_id else {
        return;
    };
    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return;
    };

    let stored = match Library::open(&library_path)
        .and_then(|library| library.hot_cues_for_track(track_id))
    {
        Ok(stored) => stored,
        Err(error) => {
            state.errors.push(format!(
                "The hot cues of the track could not be read ({error})."
            ));
            return;
        }
    };

    for cue in stored {
        let slot = cue.slot as usize;
        if slot >= HOT_CUE_SLOTS {
            // A slot outside of the eight pads of a deck is not a pad.
            continue;
        }

        if let Some(deck_state) = state.deck_mut(deck) {
            deck_state.hot_cues[slot] = Some(cue.frame);
        }

        // The engine holds the cue points of the deck, so the pads jump
        // to the frames the user stored.
        if let Some(engine) = state.engine.clone() {
            match engine.set_cue(deck, cue.slot as u32, cue.frame) {
                Ok(()) => state.dispatched.push(EngineCommand::SetCue {
                    deck,
                    slot: cue.slot as u32,
                    frame: cue.frame,
                }),
                Err(error) => {
                    state
                        .errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                }
            }
        }
    }
}
