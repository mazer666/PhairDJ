// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/phase_tests.rs — the phase of the beatgrid and the beat jumps.
//!
//! They cover the helper that puts two beatgrids on top of each other
//! (AC-M4-09, BPM-007) and the jumps of the transport (DECK-002).
//!
//! The tests of the helper use a sample rate of 48 kHz and a tempo of
//! 120 BPM: one beat is then 24 000 frames, and a quarter of a beat is
//! 6 000 frames.  The tests of the studio use the rate of the engine,
//! 44 100 Hz, where one beat is 22 050 frames.

use super::beatgrid::phase_aligned_frame;
use super::*;

/// The sample rate of the tests of the helper.
const RATE: u32 = 48_000;

/// The tempo of the tests of the helper.
const BPM: f32 = 120.0;

/// The length of one beat of the tests of the helper.
const BEAT: u64 = 24_000;

/// The length of one beat of the tests of the studio.
const ENGINE_BEAT: u64 = 22_050;

/// The length of the track of the tests.
const TOTAL_FRAMES: u64 = 1_000_000;

/// A deck with a beatgrid and a playhead.
fn deck_with_grid(state: &mut DjState, index: u32, bpm: f32, first_beat: u64, position: u64) {
    let slot = state.deck_mut(index).expect("the deck of the studio");
    slot.bpm = bpm;
    slot.first_beat_frame = Some(first_beat);
    slot.sample_rate = 44_100;
    slot.position_frames = position;
    slot.total_frames = TOTAL_FRAMES;
}

#[test]
fn two_decks_in_the_same_phase_keep_their_place() {
    let aligned = phase_aligned_frame(48_000, 0, BPM, RATE, 96_000, 0, BPM, RATE, 480_000);

    assert_eq!(aligned, 48_000);
}

#[test]
fn a_deck_a_quarter_of_a_beat_behind_moves_forward() {
    // Deck A stands on a beat, deck B a quarter of a beat later.
    let aligned = phase_aligned_frame(48_000, 0, BPM, RATE, 54_000, 0, BPM, RATE, 480_000);

    assert_eq!(aligned, 54_000);
}

#[test]
fn a_deck_half_a_beat_away_takes_the_short_way_back() {
    // Deck B stands half a beat later; the shortest way round is half
    // a beat back, so deck A moves backwards.
    let aligned = phase_aligned_frame(48_000, 0, BPM, RATE, 60_000, 0, BPM, RATE, 480_000);

    assert_eq!(aligned, 48_000 - BEAT / 2);
}

#[test]
fn the_phase_wraps_around_the_beat() {
    // Deck A stands at the end of a beat, deck B at the beginning of
    // the next one: the way round is a fifth of a beat forward.
    let aligned = phase_aligned_frame(21_600, 0, BPM, RATE, 2_400, 0, BPM, RATE, 480_000);

    assert_eq!(aligned, 26_400);
}

#[test]
fn the_target_never_points_before_the_start_of_the_track() {
    let aligned = phase_aligned_frame(3_000, 0, BPM, RATE, 21_600, 0, BPM, RATE, 480_000);

    assert_eq!(aligned, 0);
}

#[test]
fn the_target_never_points_behind_the_end_of_the_track() {
    // Deck A stands three quarters of a beat into a beat and deck B on
    // the beat itself: the way round is a quarter of a beat forward,
    // which is behind the end of the track.
    let aligned = phase_aligned_frame(474_000, 0, BPM, RATE, 0, 0, BPM, RATE, 475_000);

    assert_eq!(aligned, 474_999);
}

#[test]
fn a_deck_without_a_beatgrid_stays_where_it_is() {
    let aligned = phase_aligned_frame(48_000, 0, 0.0, RATE, 54_000, 0, BPM, RATE, 480_000);

    assert_eq!(aligned, 48_000);
}

#[test]
fn decks_with_different_tempos_and_rates_are_aligned() {
    // Deck B runs at 140 BPM in 44 100 Hz and stands a quarter of a
    // beat after its first beat: 4 725 frames.
    let aligned = phase_aligned_frame(48_000, 0, BPM, RATE, 4_725, 0, 140.0, 44_100, 480_000);

    assert_eq!(aligned, 54_000);
}

#[test]
fn changing_the_beatgrid_changes_the_alignment() {
    // The same playheads with a beatgrid that starts half a beat
    // later give another answer: the sync follows the grid, not the
    // playhead (BPM-007).
    let with_grid = phase_aligned_frame(48_000, 0, BPM, RATE, 54_000, 0, BPM, RATE, 480_000);
    let with_later_grid =
        phase_aligned_frame(48_000, 12_000, BPM, RATE, 54_000, 0, BPM, RATE, 480_000);

    assert_eq!(with_grid, 54_000);
    assert_eq!(with_later_grid, 42_000);
    assert_ne!(with_grid, with_later_grid);
}

#[test]
fn the_sync_puts_the_two_beatgrids_on_the_same_beat() {
    let mut state = DjState::without_engine();

    // Deck A stands on a beat, deck B half a beat later.
    deck_with_grid(&mut state, DECK_A, 120.0, 0, ENGINE_BEAT);
    deck_with_grid(&mut state, DECK_B, 120.0, 11_025, ENGINE_BEAT);

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    assert_eq!(state.deck(DECK_A).position_frames, 11_025);
    assert_eq!(state.deck(DECK_B).position_frames, ENGINE_BEAT);
}

#[test]
fn a_deck_without_a_beatgrid_is_not_moved_by_the_sync() {
    let mut state = DjState::without_engine();

    deck_with_grid(&mut state, DECK_A, 120.0, 0, ENGINE_BEAT);
    deck_with_grid(&mut state, DECK_B, 120.0, 11_025, ENGINE_BEAT);

    // Deck A has a tempo but no grid.
    state.deck_mut(DECK_A).unwrap().first_beat_frame = None;

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    assert_eq!(state.deck(DECK_A).position_frames, ENGINE_BEAT);
}

#[test]
fn the_sync_of_a_beatgrid_in_another_sample_rate_lands_on_the_beat() {
    let mut state = DjState::without_engine();

    // Both decks hold a file of 48 kHz at 60 BPM while the engine runs
    // at 44 100 Hz: the playheads are counted in the rate of the file.
    // One beat of the file is 48 000 frames, a quarter of it 12 000.
    {
        let slot = state.deck_mut(DECK_A).unwrap();
        slot.bpm = 60.0;
        slot.first_beat_frame = Some(0);
        slot.sample_rate = 48_000;
        slot.position_frames = 44_100;
        slot.total_frames = TOTAL_FRAMES;
    }
    {
        let slot = state.deck_mut(DECK_B).unwrap();
        slot.bpm = 60.0;
        slot.first_beat_frame = Some(0);
        slot.sample_rate = 48_000;
        slot.position_frames = 55_125;
        slot.total_frames = TOTAL_FRAMES;
    }

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    // A quarter of a beat later in 48 kHz is 60 000 frames of the file
    // and 55 125 frames of the engine.
    assert_eq!(state.deck(DECK_A).position_frames, 55_125);
}

#[test]
fn a_beat_jump_moves_the_deck_by_one_beat() {
    let mut state = DjState::without_engine();
    deck_with_grid(&mut state, DECK_A, 120.0, 0, 100_000);

    let _ = update(
        &mut state,
        DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: 1,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, 100_000 + ENGINE_BEAT);
}

#[test]
fn a_beat_jump_of_four_beats_moves_the_deck_by_four_beats() {
    let mut state = DjState::without_engine();
    deck_with_grid(&mut state, DECK_A, 120.0, 0, 100_000);

    let _ = update(
        &mut state,
        DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: 4,
        },
    );

    assert_eq!(
        state.deck(DECK_A).position_frames,
        100_000 + 4 * ENGINE_BEAT
    );
}

#[test]
fn a_beat_jump_backwards_moves_the_deck_back() {
    let mut state = DjState::without_engine();
    deck_with_grid(&mut state, DECK_A, 120.0, 0, 100_000);

    let _ = update(
        &mut state,
        DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: -1,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, 100_000 - ENGINE_BEAT);
}

#[test]
fn a_beat_jump_of_four_beats_backwards_moves_the_deck_back_by_four_beats() {
    let mut state = DjState::without_engine();
    deck_with_grid(&mut state, DECK_A, 120.0, 0, 100_000);

    let _ = update(
        &mut state,
        DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: -4,
        },
    );

    assert_eq!(
        state.deck(DECK_A).position_frames,
        100_000 - 4 * ENGINE_BEAT
    );
}

#[test]
fn a_beat_jump_stops_at_the_start_of_the_track() {
    let mut state = DjState::without_engine();
    deck_with_grid(&mut state, DECK_A, 120.0, 0, 5_000);

    let _ = update(
        &mut state,
        DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: -4,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, 0);
}

#[test]
fn a_beat_jump_stops_at_the_end_of_the_track() {
    let mut state = DjState::without_engine();
    deck_with_grid(&mut state, DECK_A, 120.0, 0, 990_000);

    let _ = update(
        &mut state,
        DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: 4,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, TOTAL_FRAMES - 1);
}

#[test]
fn a_deck_without_a_tempo_cannot_be_jumped_by_beats() {
    let mut state = DjState::without_engine();
    deck_with_grid(&mut state, DECK_A, 0.0, 0, 100_000);

    let _ = update(
        &mut state,
        DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: 1,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, 100_000);
    let notice = state.last_notice().expect("the studio says why");
    assert!(notice.contains("unknown"), "the notice was: {notice}");
    assert!(state.last_error().is_none());
}

#[test]
fn a_jump_of_an_unknown_size_is_refused() {
    let mut state = DjState::without_engine();
    deck_with_grid(&mut state, DECK_A, 120.0, 0, 100_000);

    let _ = update(
        &mut state,
        DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: 2,
        },
    );

    assert_eq!(state.deck(DECK_A).position_frames, 100_000);
    let error = state.last_error().expect("the studio says why");
    assert!(error.contains("2 beats"), "the error was: {error}");
}
