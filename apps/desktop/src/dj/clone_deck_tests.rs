// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/clone_deck_tests.rs — the tests of the clone of a deck and of the
//! history of the tracks that played.
//!
//! The two belong together: the clone is the instant double of a track
//! the DJ likes, and the history of the session tells him that he
//! already played it.

use std::path::PathBuf;

use phairdj_audio::StereoLevels;
use phairdj_core::TrackId;

use super::readback_support::{deck, headless, running};
use super::*;

// ---------------------------------------------------------------------------
// The history of the session
// ---------------------------------------------------------------------------

/// A studio whose deck A holds a track of the library.
fn studio_with_track() -> (DjState, TrackId) {
    let mut state = headless();
    let track_id = TrackId::new();

    let slot = state.deck_mut(DECK_A).expect("deck A exists");
    slot.path = Some(PathBuf::from("/music/blue-monday.flac"));
    slot.track_id = Some(track_id);
    slot.title = "Blue Monday".to_string();
    slot.artist = "Artist".to_string();
    slot.bpm = 124.0;
    slot.total_frames = 44_100 * 180;

    (state, track_id)
}

#[test]
fn a_deck_that_plays_remembers_its_track() {
    let (mut state, track_id) = studio_with_track();

    let _ = update(&mut state, DjMessage::TogglePlay { deck: DECK_A });

    assert!(state.deck(DECK_A).playing);
    assert!(
        state.is_played(track_id),
        "the track of a playing deck is in the history of the session"
    );
}

#[test]
fn a_deck_that_stops_keeps_the_track_in_the_history() {
    let (mut state, track_id) = studio_with_track();

    let _ = update(&mut state, DjMessage::TogglePlay { deck: DECK_A });
    let _ = update(&mut state, DjMessage::TogglePlay { deck: DECK_A });

    assert!(!state.deck(DECK_A).playing);
    assert!(
        state.is_played(track_id),
        "a track that played stays in the history of the session"
    );
}

#[test]
fn a_deck_without_a_track_of_the_library_joins_no_history() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::TogglePlay { deck: DECK_A });

    assert!(state.played_tracks().is_empty());
}

#[test]
fn the_engine_marks_the_track_of_a_deck_that_plays() {
    let (mut state, track_id) = studio_with_track();
    let mut snapshot = running();

    snapshot.decks[0] = deck(44_100 * 12, true, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert!(
        state.is_played(track_id),
        "the engine says that the deck plays, so the track played"
    );
}

#[test]
fn the_history_of_the_session_can_be_forgotten() {
    let (mut state, track_id) = studio_with_track();

    let _ = update(&mut state, DjMessage::TogglePlay { deck: DECK_A });
    assert!(state.is_played(track_id));

    let _ = update(&mut state, DjMessage::ResetPlayedHistory);

    assert!(state.played_tracks().is_empty());
    assert!(!state.is_played(track_id));
}

// ---------------------------------------------------------------------------
// The clone of a deck
// ---------------------------------------------------------------------------

#[test]
fn the_clone_copies_the_track_onto_the_other_deck() {
    let (mut state, track_id) = studio_with_track();

    let _ = update(&mut state, DjMessage::CloneDeckToOther(0));

    let other = state.deck(DECK_B);
    assert_eq!(other.track_id, Some(track_id));
    assert_eq!(other.title, "Blue Monday");
    assert_eq!(other.artist, "Artist");
    assert_eq!(other.bpm, 124.0);
    assert!(
        other.path.as_deref() == Some(std::path::Path::new("/music/blue-monday.flac")),
        "the other deck holds the same file"
    );
}

#[test]
fn the_clone_copies_the_tempo_the_key_lock_and_the_position() {
    let (mut state, _) = studio_with_track();

    {
        let slot = state.deck_mut(DECK_A).expect("deck A exists");
        slot.tempo_ratio = 1.08;
        slot.key_lock = true;
        slot.position_frames = 44_100 * 30;
    }

    let _ = update(&mut state, DjMessage::CloneDeckToOther(0));

    let other = state.deck(DECK_B);
    assert!(
        (other.tempo_ratio - 1.08).abs() < 0.0001,
        "the other deck plays at the tempo of the source deck"
    );
    assert!(other.key_lock, "the other deck keeps the key of the source");
    assert_eq!(
        other.position_frames,
        44_100 * 30,
        "the other deck stands at the place of the source deck"
    );
}

#[test]
fn the_clone_leaves_the_other_deck_stopped() {
    let (mut state, _) = studio_with_track();

    let _ = update(&mut state, DjMessage::CloneDeckToOther(0));

    assert!(
        !state.deck(DECK_B).playing,
        "the DJ decides when the second deck comes in"
    );
}

#[test]
fn the_clone_of_an_empty_deck_changes_nothing() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::CloneDeckToOther(0));

    assert!(!state.deck(DECK_B).is_loaded());
    assert!(
        state
            .last_notice()
            .is_some_and(|notice| notice.contains("no track to clone")),
        "the studio says why it did not clone: {:?}",
        state.last_notice()
    );
}

#[test]
fn the_clone_waits_for_the_confirmation_when_the_other_deck_plays() {
    let (mut state, track_id) = studio_with_track();

    // The other deck plays: the studio asks before it replaces the
    // track of a deck that is heard in the room.
    state.deck_mut(DECK_B).expect("deck B exists").playing = true;

    let _ = update(&mut state, DjMessage::CloneDeckToOther(0));

    assert!(state.clone_awaits_confirmation(0));
    assert!(
        !state.deck(DECK_B).is_loaded(),
        "the first click asks, it does not replace the track"
    );

    let _ = update(&mut state, DjMessage::CloneDeckToOther(0));

    assert!(!state.clone_awaits_confirmation(0));
    assert_eq!(state.deck(DECK_B).track_id, Some(track_id));
}

#[test]
fn the_clone_of_a_deck_that_plays_needs_no_confirmation() {
    let (mut state, track_id) = studio_with_track();

    // The source deck plays and the other deck is stopped: the clone
    // happens at once.
    state.deck_mut(DECK_A).expect("deck A exists").playing = true;

    let _ = update(&mut state, DjMessage::CloneDeckToOther(0));

    assert!(!state.clone_awaits_confirmation(0));
    assert_eq!(state.deck(DECK_B).track_id, Some(track_id));
}
