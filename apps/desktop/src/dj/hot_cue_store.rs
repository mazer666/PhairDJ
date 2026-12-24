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
//! A cue point remembers the sample rate its frame was counted in.  A
//! frame is a number of samples, and a second holds another number of
//! samples on another sample rate: a cue point that was set on a 44 100 Hz
//! deck is counted again before it lands on a 48 000 Hz deck, so that it
//! keeps its place in the music.
//!
//! The library is opened for the write, exactly as the phrases and the
//! waveform of a track are stored: a studio without a library keeps its
//! cue points for itself.

use std::path::Path;

use phairdj_library::{Library, StoredHotCue, DEFAULT_CUE_SAMPLE_RATE};

use super::{deck_label, DjState, EngineCommand, LoadedTrack, HOT_CUE_SLOTS};

// ---------------------------------------------------------------------------
// The sample rate of a cue point
// ---------------------------------------------------------------------------

/// The frame of a cue point in the sample rate of the engine.
///
/// The frame is counted again from the rate it was stored in to the rate
/// the engine runs at.  The arithmetic is done in `u128`, so a long track
/// cannot overflow, and the result is rounded to the nearest frame.
///
/// A rate that is not known — a rate of zero — leaves the frame alone: a
/// cue point that cannot be counted again is better than a cue point that
/// is counted wrongly.
pub(super) fn rescale_frame(frame: u64, from_rate: u32, to_rate: u32) -> u64 {
    if from_rate == 0 || to_rate == 0 || from_rate == to_rate {
        return frame;
    }

    let scaled = (frame as u128 * to_rate as u128 + (from_rate as u128 / 2)) / from_rate as u128;

    scaled.min(u64::MAX as u128) as u64
}

/// The sample rate the cue points of a deck are counted in.
///
/// The engine knows its own sample rate; a deck without an engine falls
/// back to the rate the library assumes.
fn cue_sample_rate(state: &DjState) -> u32 {
    let rate = state.sample_rate();
    if rate == 0 {
        DEFAULT_CUE_SAMPLE_RATE
    } else {
        rate
    }
}

// ---------------------------------------------------------------------------
// Storing the hot cue points
// ---------------------------------------------------------------------------

/// Store the cue point of a hot cue pad in the library.
///
/// The cue point is stored when the pad is pressed, so that the track
/// keeps it when it is loaded again.  The name and the colour the user
/// gave the pad are stored with it, and so is the sample rate the frame
/// was counted in.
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

    let sample_rate = cue_sample_rate(state);
    let label = state
        .deck(deck)
        .hot_cue_meta
        .label(slot)
        .map(str::to_string);
    let color_slot = state.deck(deck).hot_cue_meta.color_slot(slot);

    let mut cue = StoredHotCue::new(slot as u8, frame).with_sample_rate(sample_rate);
    if let Some(label) = label {
        cue = cue.with_label(label);
    }
    if let Some(color_slot) = color_slot {
        cue = cue.with_color_slot(color_slot);
    }

    let stored =
        Library::open(&library_path).and_then(|library| library.set_hot_cue(track_id, &cue));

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
/// The name and the colour of the pads come back with them.
///
/// The frames are counted again into the sample rate of the engine, so
/// that a cue point that was set on a deck with another sample rate
/// keeps its place in the music.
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

    let engine_rate = cue_sample_rate(state);

    for cue in stored {
        let slot = cue.slot as usize;
        if slot >= HOT_CUE_SLOTS {
            // A slot outside of the eight pads of a deck is not a pad.
            continue;
        }

        // The frame was counted in the rate of the deck that stored it;
        // the deck of the user runs at another rate.
        let frame = rescale_frame(cue.frame, cue.sample_rate, engine_rate);

        if let Some(deck_state) = state.deck_mut(deck) {
            deck_state.hot_cues[slot] = Some(frame);
            deck_state.hot_cue_meta.set_label(slot, cue.label.clone());
            deck_state.hot_cue_meta.set_color_slot(slot, cue.color_slot);
        }

        // The engine holds the cue points of the deck, so the pads jump
        // to the frames the user stored.
        if let Some(engine) = state.engine.clone() {
            match engine.set_cue(deck, cue.slot as u32, frame) {
                Ok(()) => state.dispatched.push(EngineCommand::SetCue {
                    deck,
                    slot: cue.slot as u32,
                    frame,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_of_the_same_rate_stays_where_it_is() {
        assert_eq!(rescale_frame(44_100, 44_100, 44_100), 44_100);
    }

    #[test]
    fn a_frame_of_44_100_hz_lands_on_a_48_000_hz_deck() {
        assert_eq!(rescale_frame(44_100, 44_100, 48_000), 48_000);
        assert_eq!(rescale_frame(88_200, 44_100, 48_000), 96_000);
    }

    #[test]
    fn a_frame_of_48_000_hz_lands_on_a_44_100_hz_deck() {
        assert_eq!(rescale_frame(48_000, 48_000, 44_100), 44_100);
        assert_eq!(rescale_frame(96_000, 48_000, 44_100), 88_200);
    }

    #[test]
    fn a_frame_is_rounded_to_the_nearest_frame() {
        // 44 100 Hz and 48 000 Hz differ by 3 900 frames in a second.
        assert_eq!(rescale_frame(44_100, 44_100, 48_000), 48_000);
        assert_eq!(rescale_frame(1, 44_100, 48_000), 1);
        assert_eq!(rescale_frame(22_050, 44_100, 48_000), 24_000);
    }

    #[test]
    fn a_rate_that_is_not_known_leaves_the_frame_alone() {
        assert_eq!(rescale_frame(44_100, 0, 48_000), 44_100);
        assert_eq!(rescale_frame(44_100, 44_100, 0), 44_100);
    }
}
