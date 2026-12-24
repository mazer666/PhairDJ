// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/quantize_tests.rs — the tests of the quantize mode of a deck.
//!
//! The quantize mode snaps the hot cue points, the auto loop and the
//! beat-rolls of a deck to the beats of its beatgrid.  The tests cover
//! the snapping itself, the decks that cannot be snapped and the places
//! the studio snaps.

use super::*;

/// The rate the engine runs at in the tests.
const RATE: u32 = 44_100;

/// The tempo of the track in the tests, in beats per minute.
///
/// At 120 BPM a beat is half a second long: 22050 frames at the rate of
/// the engine.
const BPM: f32 = 120.0;

/// The length of one beat of the grid, in frames.
const BEAT: u64 = 22_050;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// Give the deck A a beatgrid of 120 BPM that starts at the beginning.
fn with_beatgrid(state: &mut DjState) {
    let slot = state.deck_mut(DECK_A).unwrap();

    slot.bpm = BPM;
    slot.sample_rate = RATE;
    slot.first_beat_frame = Some(0);
    slot.total_frames = 10 * RATE as u64;
}

// ---------------------------------------------------------------------------
// The snapping
// ---------------------------------------------------------------------------

#[test]
fn a_frame_snaps_back_to_the_beat_behind_it() {
    let mut state = headless();
    with_beatgrid(&mut state);

    let snapped = super::quantize::quantize_frame_to_beat(5_000, state.deck(DECK_A), RATE);

    assert_eq!(
        snapped, 0,
        "the frame before the middle of a beat snaps back"
    );
}

#[test]
fn a_frame_snaps_forward_to_the_beat_after_it() {
    let mut state = headless();
    with_beatgrid(&mut state);

    let snapped = super::quantize::quantize_frame_to_beat(15_000, state.deck(DECK_A), RATE);

    assert_eq!(
        snapped, BEAT,
        "the frame after the middle of a beat snaps forward"
    );
}

#[test]
fn a_frame_on_a_beat_stays_where_it_is() {
    let mut state = headless();
    with_beatgrid(&mut state);

    let snapped = super::quantize::quantize_frame_to_beat(BEAT, state.deck(DECK_A), RATE);

    assert_eq!(snapped, BEAT, "a frame that is a beat stays a beat");
}

#[test]
fn a_deck_without_the_quantize_mode_keeps_the_frame() {
    let mut state = headless();
    with_beatgrid(&mut state);
    state.deck_mut(DECK_A).unwrap().quantize_enabled = false;

    let snapped = super::quantize::quantize_frame_to_beat(15_000, state.deck(DECK_A), RATE);

    assert_eq!(snapped, 15_000, "the frame stays where the playhead is");
}

#[test]
fn a_deck_without_a_tempo_keeps_the_frame() {
    let mut state = headless();
    with_beatgrid(&mut state);
    state.deck_mut(DECK_A).unwrap().bpm = 0.0;

    let snapped = super::quantize::quantize_frame_to_beat(15_000, state.deck(DECK_A), RATE);

    assert_eq!(
        snapped, 15_000,
        "without a tempo there is no beat to snap to"
    );
}

#[test]
fn a_deck_without_a_beatgrid_snaps_to_the_tempo_of_the_track() {
    let mut state = headless();
    state.deck_mut(DECK_A).unwrap().bpm = BPM;
    state.deck_mut(DECK_A).unwrap().sample_rate = RATE;
    state.deck_mut(DECK_A).unwrap().total_frames = 10 * RATE as u64;

    let snapped = super::quantize::quantize_frame_to_beat(15_000, state.deck(DECK_A), RATE);

    assert_eq!(
        snapped, BEAT,
        "the grid of the tempo of the track starts at the beginning"
    );
}

#[test]
fn a_snapped_frame_stays_inside_the_track() {
    let mut state = headless();
    with_beatgrid(&mut state);
    state.deck_mut(DECK_A).unwrap().total_frames = 20_000;

    let snapped = super::quantize::quantize_frame_to_beat(19_000, state.deck(DECK_A), RATE);

    assert_eq!(
        snapped, 19_999,
        "the beat does not lie behind the end of the track"
    );
}

// ---------------------------------------------------------------------------
// The places the studio snaps
// ---------------------------------------------------------------------------

#[test]
fn a_hot_cue_point_lands_on_a_beat() {
    let mut state = headless();
    with_beatgrid(&mut state);
    state.deck_mut(DECK_A).unwrap().position_frames = 15_000;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );

    assert_eq!(
        state.deck(DECK_A).hot_cue(0),
        Some(BEAT),
        "the pad of the first bank holds the beat"
    );
}

#[test]
fn a_hot_cue_point_stays_where_the_playhead_is_without_the_quantize_mode() {
    let mut state = headless();
    with_beatgrid(&mut state);
    state.deck_mut(DECK_A).unwrap().position_frames = 15_000;
    state.deck_mut(DECK_A).unwrap().quantize_enabled = false;

    let _ = update(
        &mut state,
        DjMessage::HotCuePad {
            deck: DECK_A,
            slot: 0,
        },
    );

    assert_eq!(
        state.deck(DECK_A).hot_cue(0),
        Some(15_000),
        "the pad holds the playhead"
    );
}

#[test]
fn the_loop_of_a_deck_starts_on_a_beat_and_keeps_its_length() {
    let mut state = headless();
    with_beatgrid(&mut state);
    state.deck_mut(DECK_A).unwrap().position_frames = 15_000;

    let (start, end) = state.placed_loop_region(DECK_A, 4);
    let (raw_start, raw_end) = state.loop_region(DECK_A);

    assert_eq!(start, BEAT, "the loop starts on the beat");
    assert_eq!(
        end - start,
        raw_end - raw_start,
        "the loop is as long as it was"
    );
}

#[test]
fn the_beat_roll_of_a_deck_starts_on_a_beat_and_keeps_its_length() {
    let mut state = headless();
    with_beatgrid(&mut state);
    state.deck_mut(DECK_A).unwrap().position_frames = 15_000;

    let (start, end) = state.placed_beat_roll_region(DECK_A, 1.0);
    let (raw_start, raw_end) = state.beat_roll_region(DECK_A, 1.0);

    assert_eq!(start, BEAT, "the beat-roll starts on the beat");
    assert_eq!(
        end - start,
        raw_end - raw_start,
        "the beat-roll is as long as it was"
    );
}

// ---------------------------------------------------------------------------
// The mode
// ---------------------------------------------------------------------------

#[test]
fn the_quantize_mode_of_a_deck_starts_engaged() {
    let state = headless();

    assert!(
        state.deck(DECK_A).quantize_enabled,
        "the cue points of a deck belong to the beats of the grid"
    );
}

#[test]
fn the_quantize_mode_of_a_deck_is_switched() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::ToggleQuantize { deck: DECK_A });

    assert!(
        !state.deck(DECK_A).quantize_enabled,
        "the mode of deck A is off"
    );
    assert!(
        state.deck(DECK_B).quantize_enabled,
        "the mode of deck B is untouched"
    );

    let _ = update(&mut state, DjMessage::ToggleQuantize { deck: DECK_A });

    assert!(
        state.deck(DECK_A).quantize_enabled,
        "the mode of deck A is on again"
    );
}
