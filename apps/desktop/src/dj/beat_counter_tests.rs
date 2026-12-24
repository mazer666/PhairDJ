// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/beat_counter_tests.rs — the tests of the beat counter and of the
//! time readout of a deck.
//!
//! The beat counter answers in which bar the deck is and which beat of
//! that bar runs now.  The time readout shows the time that is left or
//! the time that ran, and marks the last thirty seconds of a track.
//!
//! The tests read the pure functions of the two modules, so they run
//! without an audio device.

use super::*;

use super::beat_counter::{beat_position, deck_beat_position};
use super::test_support::RATE;
use super::time_display::{
    elapsed_seconds, format_duration, is_ending_soon, remaining_seconds, time_label,
};

/// The threshold of the warning the shipped settings name.
const ENDING_SOON_SECONDS: f32 = phairdj_core::config::ENDING_SOON_SECONDS_DEFAULT;

/// The tempo of the tracks of the tests.
const BPM: f32 = 120.0;

/// The number of frames of one beat at 120 BPM and 44.1 kHz.
const BEAT_FRAMES: u64 = 22_050;

/// A deck with a beatgrid of 120 BPM and a known length.
fn deck_with_grid() -> DeckState {
    let mut deck = DeckState::with_pitch_range(DECK_A, 8.0);

    deck.bpm = BPM;
    deck.first_beat_frame = Some(0);
    deck.sample_rate = RATE;
    deck.total_frames = RATE as u64 * 200;
    deck.position_frames = 0;
    deck.playing = true;

    deck
}

/// A deck whose track lasts the given number of seconds.
fn deck_with_length(seconds: u32) -> DeckState {
    let mut deck = deck_with_grid();

    deck.total_frames = RATE as u64 * seconds as u64;

    deck
}

// ---------------------------------------------------------------------------
// The bar and the beat
// ---------------------------------------------------------------------------

#[test]
fn the_first_beat_of_the_grid_is_the_downbeat_of_the_first_bar() {
    let place = beat_position(0, RATE, BPM, Some(0)).expect("the grid is known");

    assert_eq!(place.bar_number, 1);
    assert_eq!(place.beat_in_bar, 1);
    assert!((place.beat_phase - 0.0).abs() < f32::EPSILON);
}

#[test]
fn every_beat_of_a_bar_is_counted_in_four_four() {
    for beat in 1..=4u8 {
        let position = beat_position((beat as u64 - 1) * BEAT_FRAMES, RATE, BPM, Some(0))
            .expect("the grid is known");

        assert_eq!(position.bar_number, 1, "beat {beat} stays in the first bar");
        assert_eq!(position.beat_in_bar, beat);
    }
}

#[test]
fn the_counter_wraps_at_the_bar_boundary() {
    // The fourth beat of the first bar is the last beat of that bar.
    let last = beat_position(3 * BEAT_FRAMES, RATE, BPM, Some(0)).expect("the grid is known");
    assert_eq!(last.bar_number, 1);
    assert_eq!(last.beat_in_bar, 4);

    // One beat later the deck is on the downbeat of the next bar.
    let next = beat_position(4 * BEAT_FRAMES, RATE, BPM, Some(0)).expect("the grid is known");
    assert_eq!(next.bar_number, 2);
    assert_eq!(next.beat_in_bar, 1);
}

#[test]
fn the_phase_counts_the_place_inside_the_beat() {
    let half = beat_position(BEAT_FRAMES / 2, RATE, BPM, Some(0)).expect("the grid is known");

    assert_eq!(half.beat_in_bar, 1);
    assert!((half.beat_phase - 0.5).abs() < 0.001);
}

#[test]
fn a_grid_that_starts_late_counts_from_its_first_beat() {
    // The grid starts half a second into the track.
    let place =
        beat_position(BEAT_FRAMES, RATE, BPM, Some(BEAT_FRAMES)).expect("the grid is known");

    assert_eq!(place.bar_number, 1);
    assert_eq!(place.beat_in_bar, 1);
}

#[test]
fn a_deck_without_a_tempo_has_no_bar_and_no_beat() {
    // A track that was not analysed has no tempo: the counter answers
    // with nothing rather than with a wrong number.
    assert!(beat_position(0, RATE, 0.0, None).is_none());
    assert!(beat_position(0, RATE, BPM, None).is_some());

    // A deck without a known sample rate cannot count anything.
    assert!(beat_position(0, 0, BPM, Some(0)).is_none());
}

#[test]
fn a_deck_without_a_beatgrid_has_no_bar_number() {
    let mut deck = deck_with_grid();
    deck.bpm = 0.0;
    deck.first_beat_frame = None;

    assert!(deck_beat_position(&deck, RATE).is_none());
}

#[test]
fn the_deck_counts_the_beats_of_its_own_grid() {
    let mut deck = deck_with_grid();
    deck.position_frames = 8 * BEAT_FRAMES;

    let place = deck_beat_position(&deck, RATE).expect("the grid is known");

    // Eight beats are two bars.
    assert_eq!(place.bar_number, 3);
    assert_eq!(place.beat_in_bar, 1);
}

// ---------------------------------------------------------------------------
// The time of the deck
// ---------------------------------------------------------------------------

#[test]
fn the_deck_shows_the_time_that_is_left_by_default() {
    let mut deck = deck_with_length(200);
    deck.position_frames = RATE as u64 * 100;

    assert!(deck.time_remaining_mode);
    assert_eq!(time_label(&deck, RATE), "-01:40");
}

#[test]
fn the_deck_can_show_the_time_that_ran() {
    let mut deck = deck_with_length(200);
    deck.position_frames = RATE as u64 * 102;
    deck.time_remaining_mode = false;

    assert_eq!(time_label(&deck, RATE), "01:42");
}

#[test]
fn the_remaining_and_the_elapsed_time_add_up_to_the_length_of_the_track() {
    let mut deck = deck_with_length(200);
    deck.position_frames = RATE as u64 * 75;

    assert!((elapsed_seconds(&deck, RATE) - 75.0).abs() < 0.001);
    assert!((remaining_seconds(&deck, RATE) - 125.0).abs() < 0.001);
}

#[test]
fn a_deck_without_a_known_length_shows_no_time() {
    let mut deck = deck_with_grid();
    deck.total_frames = 0;

    assert_eq!(time_label(&deck, RATE), "--:--");
}

#[test]
fn the_counter_never_shows_more_time_than_the_track_has() {
    // The counter counts whole seconds and does not round up.
    assert_eq!(format_duration(29.9), "00:29");
    assert_eq!(format_duration(0.0), "00:00");
    assert_eq!(format_duration(3599.0), "59:59");
}

#[test]
fn the_deck_warns_in_the_last_thirty_seconds_of_a_track() {
    let mut deck = deck_with_length(200);

    // Thirty-one seconds are left: the deck does not warn yet.
    deck.position_frames = RATE as u64 * 169;
    assert!(!is_ending_soon(&deck, RATE, ENDING_SOON_SECONDS));

    // Thirty seconds are left: the deck warns.
    deck.position_frames = RATE as u64 * 170;
    assert!(is_ending_soon(&deck, RATE, ENDING_SOON_SECONDS));

    // The last seconds of the track keep the warning.
    deck.position_frames = RATE as u64 * 199;
    assert!(is_ending_soon(&deck, RATE, ENDING_SOON_SECONDS));
}

#[test]
fn a_deck_that_does_not_play_does_not_warn() {
    let mut deck = deck_with_length(200);
    deck.position_frames = RATE as u64 * 199;
    deck.playing = false;

    assert!(!is_ending_soon(&deck, RATE, ENDING_SOON_SECONDS));
}

#[test]
fn a_track_shorter_than_the_warning_is_not_marked() {
    let mut deck = deck_with_length(20);
    deck.position_frames = RATE as u64 * 19;

    // The track ends before the DJ could react to the warning.
    assert!(!is_ending_soon(&deck, RATE, ENDING_SOON_SECONDS));
}

// ---------------------------------------------------------------------------
// The switch of the readout
// ---------------------------------------------------------------------------

#[test]
fn the_readout_of_a_deck_is_switched_between_remaining_and_elapsed() {
    let mut state = DjState::without_engine();

    assert!(state.deck(DECK_A).time_remaining_mode);
    assert!(state.deck(DECK_B).time_remaining_mode);

    let _ = update(&mut state, DjMessage::ToggleTimeDisplay { deck: DECK_A });

    assert!(!state.deck(DECK_A).time_remaining_mode);
    // The other deck keeps its own mode.
    assert!(state.deck(DECK_B).time_remaining_mode);

    let _ = update(&mut state, DjMessage::ToggleTimeDisplay { deck: DECK_A });

    assert!(state.deck(DECK_A).time_remaining_mode);
}

#[test]
fn the_readout_of_an_unknown_deck_changes_nothing() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::ToggleTimeDisplay { deck: 7 });

    assert!(state.deck(DECK_A).time_remaining_mode);
    assert!(state.deck(DECK_B).time_remaining_mode);
}
