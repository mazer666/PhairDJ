// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the tap tempo of a deck.
//!
//! They cover the tempo the taps stand for, the pause that starts a new
//! sequence and the storage of the tempo as a manual override.

use phairdj_library::Library;

use super::test_support::{library_with_track, studio_with_library};
use super::*;

/// A studio without an engine and without a track.
fn studio() -> DjState {
    DjState::without_engine()
}

/// The tempo of the deck, rounded to a hundredth.
fn tempo(state: &DjState) -> f32 {
    (state.deck(DECK_A).bpm * 100.0).round() / 100.0
}

#[test]
fn two_taps_that_are_half_a_second_apart_are_120_bpm() {
    let mut state = studio();

    tap::tap_bpm_at(&mut state, DECK_A as usize, 0);
    assert_eq!(state.deck(DECK_A).bpm, 0.0, "one tap is no tempo");

    tap::tap_bpm_at(&mut state, DECK_A as usize, 500);

    assert_eq!(tempo(&state), 120.0);
}

#[test]
fn the_mean_gap_of_the_taps_gives_the_tempo() {
    let mut state = studio();

    tap::tap_bpm_at(&mut state, DECK_A as usize, 0);
    tap::tap_bpm_at(&mut state, DECK_A as usize, 400);
    tap::tap_bpm_at(&mut state, DECK_A as usize, 800);

    assert_eq!(tempo(&state), 150.0);
}

#[test]
fn a_pause_of_more_than_two_and_a_half_seconds_starts_a_new_sequence() {
    let mut state = studio();

    tap::tap_bpm_at(&mut state, DECK_A as usize, 0);
    tap::tap_bpm_at(&mut state, DECK_A as usize, 3_000);

    // The second tap came after the pause: the studio waits for the
    // next one instead of reading a tempo out of two far apart taps.
    assert_eq!(state.deck(DECK_A).bpm, 0.0);

    tap::tap_bpm_at(&mut state, DECK_A as usize, 3_500);
    assert_eq!(tempo(&state), 120.0);
}

#[test]
fn a_tapped_tempo_stays_inside_the_range_of_a_record() {
    let mut state = studio();

    // Two taps in the same millisecond: the fastest tempo possible.
    tap::tap_bpm_at(&mut state, DECK_A as usize, 0);
    tap::tap_bpm_at(&mut state, DECK_A as usize, 0);
    assert_eq!(tempo(&state), tap::TAP_MAX_BPM);

    // Two taps two seconds apart: the slowest tempo a record has.
    let mut state = studio();
    tap::tap_bpm_at(&mut state, DECK_A as usize, 0);
    tap::tap_bpm_at(&mut state, DECK_A as usize, 2_000);
    assert_eq!(tempo(&state), tap::TAP_MIN_BPM);
}

#[test]
fn only_the_last_taps_of_a_long_sequence_count() {
    let mut state = studio();

    // Six taps of a second each are a tempo of 60 BPM; the seventh tap
    // falls out of the list of the taps.
    for second in 0..7 {
        tap::tap_bpm_at(&mut state, DECK_A as usize, second * 1_000);
    }

    assert_eq!(
        state.deck(DECK_A).tap_timestamps_ms.len(),
        tap::TAP_MAX_TAPS
    );
    assert_eq!(tempo(&state), 60.0);
}

#[test]
fn a_tapped_tempo_is_stored_as_a_manual_override() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    let mut state = studio_with_library(&library_path, track_id);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.first_beat_frame = Some(44_100);
        deck.sample_rate = 44_100;
    }

    tap::tap_bpm_at(&mut state, DECK_A as usize, 0);
    tap::tap_bpm_at(&mut state, DECK_A as usize, 500);

    assert_eq!(tempo(&state), 120.0);

    let library = Library::open(&library_path).expect("the library opens");
    let record = library
        .get_beatgrid(track_id)
        .expect("the grid is read")
        .expect("the grid is stored");
    assert_eq!(record.bpm, 120.0);
    assert_eq!(record.first_beat_frame, 44_100);
    assert!(record.manual_override);
}

#[test]
fn the_taps_of_a_deck_do_not_touch_the_other_deck() {
    let mut state = studio();

    tap::tap_bpm_at(&mut state, DECK_A as usize, 0);
    tap::tap_bpm_at(&mut state, DECK_A as usize, 500);

    assert_eq!(state.deck(DECK_B).bpm, 0.0);
    assert!(state.deck(DECK_B).tap_timestamps_ms.is_empty());
}
