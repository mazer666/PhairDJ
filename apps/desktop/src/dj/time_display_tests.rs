// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/time_display_tests.rs — the tests of the warning about the end of a
//! track and of the alert of the mixer.
//!
//! The threshold of the warning comes from the settings of the user; the
//! studio carries no second copy of it.  The alert of the mixer names the
//! deck that ends soon and the time that is left, so that the DJ knows
//! which track has to be cued.

use super::*;

use super::test_support::RATE;
use super::time_display::ending_alert_text;

/// A deck whose track lasts the given number of seconds and that plays.
fn playing_deck_with_length(seconds: u32) -> DeckState {
    let mut deck = DeckState::with_pitch_range(DECK_A, 8.0);

    deck.sample_rate = RATE;
    deck.total_frames = RATE as u64 * seconds as u64;
    deck.position_frames = 0;
    deck.playing = true;

    deck
}

// ---------------------------------------------------------------------------
// The threshold
// ---------------------------------------------------------------------------

#[test]
fn the_threshold_of_the_studio_is_the_one_of_the_settings() {
    let mut state = DjState::without_engine();

    assert_eq!(state.ending_soon_seconds(), 30.0);

    state.set_ending_soon_seconds(45.0);

    assert_eq!(state.ending_soon_seconds(), 45.0);
}

#[test]
fn a_threshold_outside_the_accepted_range_is_brought_into_it() {
    let mut state = DjState::without_engine();

    state.set_ending_soon_seconds(1.0);
    assert_eq!(state.ending_soon_seconds(), 5.0);

    state.set_ending_soon_seconds(500.0);
    assert_eq!(state.ending_soon_seconds(), 120.0);

    state.set_ending_soon_seconds(f32::NAN);
    assert_eq!(state.ending_soon_seconds(), 30.0);
}

#[test]
fn a_longer_threshold_warns_later() {
    let mut state = DjState::without_engine();
    state.set_ending_soon_seconds(60.0);

    {
        let deck = state.deck_mut(DECK_A).expect("deck A");
        *deck = playing_deck_with_length(200);
        deck.position_frames = RATE as u64 * 150;
    }

    // Fifty seconds are left: the deck with a threshold of 60 seconds
    // warns, the deck with a threshold of 30 seconds does not.
    assert!(state.deck_is_ending_soon(DECK_A));

    state.set_ending_soon_seconds(30.0);

    assert!(!state.deck_is_ending_soon(DECK_A));
}

// ---------------------------------------------------------------------------
// The text of the alert
// ---------------------------------------------------------------------------

#[test]
fn the_alert_names_the_deck_and_the_time_that_is_left() {
    assert_eq!(ending_alert_text(DECK_A, 14.0), "DECK A ENDS IN 14s");
    assert_eq!(ending_alert_text(DECK_B, 5.0), "DECK B ENDS IN 5s");
}

#[test]
fn the_alert_counts_whole_seconds() {
    assert_eq!(ending_alert_text(DECK_A, 14.4), "DECK A ENDS IN 14s");
    assert_eq!(ending_alert_text(DECK_A, 14.6), "DECK A ENDS IN 15s");
    assert_eq!(ending_alert_text(DECK_A, 0.0), "DECK A ENDS IN 0s");
}

#[test]
fn a_deck_that_does_not_end_soon_has_no_alert() {
    let mut state = DjState::without_engine();

    {
        let deck = state.deck_mut(DECK_A).expect("deck A");
        *deck = playing_deck_with_length(200);
        deck.position_frames = RATE as u64 * 100;
    }

    assert_eq!(state.ending_alert_text(DECK_A), None);
}

#[test]
fn a_deck_that_ends_soon_has_an_alert() {
    let mut state = DjState::without_engine();

    {
        let deck = state.deck_mut(DECK_A).expect("deck A");
        *deck = playing_deck_with_length(200);
        deck.position_frames = RATE as u64 * 186;
    }

    // Fourteen seconds are left.
    assert_eq!(
        state.ending_alert_text(DECK_A),
        Some(String::from("DECK A ENDS IN 14s"))
    );
}

#[test]
fn the_alert_of_a_deck_does_not_hide_the_alert_of_the_other_deck() {
    // The DJ has to see the track that ends first, whichever deck it is
    // on: the alert of one deck never replaces the alert of the other.
    let mut state = DjState::without_engine();

    {
        let deck = state.deck_mut(DECK_A).expect("deck A");
        *deck = playing_deck_with_length(200);
        deck.position_frames = RATE as u64 * 190;
    }

    {
        let deck = state.deck_mut(DECK_B).expect("deck B");
        *deck = playing_deck_with_length(200);
        deck.position_frames = RATE as u64 * 195;
    }

    assert_eq!(
        state.ending_alert_text(DECK_A),
        Some(String::from("DECK A ENDS IN 10s"))
    );
    assert_eq!(
        state.ending_alert_text(DECK_B),
        Some(String::from("DECK B ENDS IN 5s"))
    );
}

#[test]
fn a_deck_that_does_not_play_has_no_alert() {
    let mut state = DjState::without_engine();

    {
        let deck = state.deck_mut(DECK_A).expect("deck A");
        *deck = playing_deck_with_length(200);
        deck.position_frames = RATE as u64 * 199;
        deck.playing = false;
    }

    assert_eq!(state.ending_alert_text(DECK_A), None);
}
