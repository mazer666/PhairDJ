// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/focus_tests.rs — the tests of the focused deck and of the rescue
//! blend.
//!
//! They cover the two promises of the new part of the studio:
//!
//!   * the rescue blend starts the deck that comes in and blends over
//!     to it, and it refuses cleanly when that deck waits without a
//!     track,
//!   * the focus of the studio moves from one deck to the other and
//!     never names a deck that is not there.

use std::path::PathBuf;

use super::*;

/// The tempo of the decks of the tests.
const BPM: f32 = 120.0;

/// The file of the track of the tests.
const TRACK: &str = "/music/blue-monday.flac";

/// The length of the track of the tests, in frames.
const TRACK_FRAMES: u64 = 44_100 * 180;

/// A studio with a track on both decks.
///
/// The studio has no engine: the tests move the playhead by hand, the
/// way the engine would move it.
fn studio() -> DjState {
    let mut state = DjState::without_engine();

    for deck in [DECK_A, DECK_B] {
        if let Some(slot) = state.deck_mut(deck) {
            slot.bpm = BPM;
            slot.tempo_ratio = 1.0;
            slot.position_frames = 0;
            slot.total_frames = TRACK_FRAMES;
            slot.path = Some(PathBuf::from(TRACK));
        }
    }

    state
}

/// A studio whose second deck waits without a track.
fn studio_without_second_track() -> DjState {
    let mut state = studio();

    if let Some(slot) = state.deck_mut(DECK_B) {
        slot.path = None;
    }

    state
}

#[test]
fn the_rescue_starts_the_deck_that_comes_in_and_blends_over_to_it() {
    let mut state = studio();

    assert!(
        !state.deck(DECK_B).playing,
        "the deck waits before the rescue"
    );

    let _ = update(
        &mut state,
        DjMessage::RescueBlend {
            from_deck: DECK_A as usize,
        },
    );

    assert!(state.deck(DECK_B).playing, "the deck that comes in starts");
    assert!(state.macros().is_replaying(), "the blend runs");
    assert_eq!(state.macros().replay_name(), Some("Smooth Blend"));
}

#[test]
fn the_rescue_blends_into_the_other_deck_of_the_ending_deck() {
    let mut state = studio();

    let _ = update(
        &mut state,
        DjMessage::RescueBlend {
            from_deck: DECK_B as usize,
        },
    );

    assert!(state.deck(DECK_A).playing, "deck A comes in");
    assert!(state.macros().is_replaying(), "the blend runs");
}

#[test]
fn the_rescue_refuses_a_deck_without_a_track() {
    let mut state = studio_without_second_track();

    let _ = update(
        &mut state,
        DjMessage::RescueBlend {
            from_deck: DECK_A as usize,
        },
    );

    assert!(!state.deck(DECK_B).playing, "an empty deck does not start");
    assert!(!state.macros().is_replaying(), "no blend without a track");
    assert!(
        state.last_notice().is_some(),
        "the studio says why it refused"
    );
}

#[test]
fn the_rescue_refuses_a_deck_that_is_not_there() {
    let mut state = studio();

    let _ = update(&mut state, DjMessage::RescueBlend { from_deck: 7 });

    assert!(!state.macros().is_replaying(), "no blend without a deck");
    assert!(state.last_notice().is_some(), "the studio says why");
}

#[test]
fn the_focus_starts_on_the_first_deck() {
    let state = DjState::without_engine();

    assert_eq!(state.focused_deck(), 0);
    assert_eq!(state.focused_deck_label(), "A");
}

#[test]
fn the_focus_moves_to_the_other_deck() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::ToggleFocusedDeck);
    assert_eq!(state.focused_deck(), 1);
    assert_eq!(state.focused_deck_label(), "B");

    let _ = update(&mut state, DjMessage::ToggleFocusedDeck);
    assert_eq!(state.focused_deck(), 0);
}

#[test]
fn the_focus_is_put_on_a_deck() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::SetFocusedDeck(1));

    assert_eq!(state.focused_deck(), 1);
}

#[test]
fn a_deck_that_is_not_there_cannot_take_the_focus() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::SetFocusedDeck(7));

    assert_eq!(state.focused_deck(), 0, "the focus stays where it is");
    assert!(state.last_notice().is_some(), "the studio says why");
}
