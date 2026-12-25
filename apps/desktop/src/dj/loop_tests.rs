// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/loop_tests.rs — the tests of the read-back of the loop.
//!
//! The engine is the one that knows whether a loop runs: the end of a
//! beat-roll and the release of the slip mode clear the loop in the
//! engine, and the interface has to follow it.  The tick of the studio
//! reads the loop of every deck back from the engine, so the region
//! that the interface shows is the region that runs (DECK-001).
//!
//! The tests that need the engine run on the engine of the machine: on
//! a machine without an audio device the engine exists, but it does not
//! play.

use super::*;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// A studio with the real engine of the machine.
fn studio_with_engine() -> DjState {
    DjState::new()
}

/// The frame the loop of the tests starts at.
const LOOP_START: u64 = 44_100;

/// The frame the loop of the tests ends at.
const LOOP_END: u64 = 88_200;

// ---------------------------------------------------------------------------
// The read-back of the loop
// ---------------------------------------------------------------------------

#[test]
fn the_loop_of_a_deck_comes_back_from_the_engine() {
    let mut state = studio_with_engine();

    if !state.is_ready() {
        // Without an audio device there is no engine to ask: the studio
        // shows no loop it does not know of.
        assert!(state.deck(DECK_A).loop_region.is_none());
        return;
    }

    let engine = state.engine.clone().expect("the engine runs");
    engine
        .set_loop(DECK_A, LOOP_START, LOOP_END, true)
        .expect("the engine takes the loop");

    state.refresh();

    assert_eq!(state.deck(DECK_A).loop_region, Some((LOOP_START, LOOP_END)));
    assert!(state.deck(DECK_A).loop_enabled);
}

#[test]
fn the_engine_clears_the_loop_of_the_interface() {
    let mut state = studio_with_engine();

    if !state.is_ready() {
        assert!(state.deck(DECK_A).loop_region.is_none());
        return;
    }

    let engine = state.engine.clone().expect("the engine runs");
    engine
        .set_loop(DECK_A, LOOP_START, LOOP_END, true)
        .expect("the engine takes the loop");

    state.refresh();
    assert!(state.deck(DECK_A).loop_enabled);

    // The engine drops the loop — the end of a beat-roll and the
    // release of the slip mode do that in the engine.
    engine.clear_loop(DECK_A).expect("the engine drops the loop");

    state.refresh();

    assert_eq!(state.deck(DECK_A).loop_region, None);
    assert!(!state.deck(DECK_A).loop_enabled);
}

#[test]
fn the_beat_roll_is_over_when_the_engine_holds_no_loop() {
    let mut state = studio_with_engine();

    if !state.is_ready() {
        return;
    }

    // The beat-roll runs on a loop of the engine: an engine that holds
    // no loop has no beat-roll.
    state.deck_mut(DECK_A).unwrap().beat_roll_beats = Some(4.0);

    state.refresh();

    assert_eq!(state.deck(DECK_A).beat_roll_beats, None);
}

#[test]
fn the_decks_keep_their_own_loop() {
    let mut state = studio_with_engine();

    if !state.is_ready() {
        return;
    }

    let engine = state.engine.clone().expect("the engine runs");
    engine
        .set_loop(DECK_A, LOOP_START, LOOP_END, true)
        .expect("the engine takes the loop");

    state.refresh();

    assert_eq!(state.deck(DECK_A).loop_region, Some((LOOP_START, LOOP_END)));
    assert_eq!(state.deck(DECK_B).loop_region, None);
    assert!(!state.deck(DECK_B).loop_enabled);
}

#[test]
fn a_studio_without_an_engine_keeps_the_loop_it_was_given() {
    let mut state = DjState::without_engine();

    state.deck_mut(DECK_A).unwrap().loop_region = Some((LOOP_START, LOOP_END));
    state.deck_mut(DECK_A).unwrap().loop_enabled = true;

    state.refresh();

    // Without an engine there is nothing to read back: the studio keeps
    // the loop it was given and never invents one.
    assert_eq!(state.deck(DECK_A).loop_region, Some((LOOP_START, LOOP_END)));
    assert!(state.deck(DECK_A).loop_enabled);
}
