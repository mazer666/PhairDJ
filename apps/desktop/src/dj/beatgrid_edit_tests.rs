// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the manual editing of the beatgrid of a deck.
//!
//! They cover the downbeat under the playhead, the fine shift of the
//! grid and the storage of both as a manual override.

use std::path::PathBuf;

use phairdj_library::Library;

use super::beat_counter::deck_beat_position;
use super::test_support::{library_with_track, studio_with_library, RATE};
use super::*;
use crate::waveform::beat_tick_times;

/// The length of the track of the tests, in frames of the engine.
const TRACK_FRAMES: u64 = 44_100 * 180;

/// The file of the track of the tests.
const TRACK_FILE: &str = "/music/blue-monday.flac";

/// A studio with a beatgrid on deck A.
///
/// The grid lies at the frame 44 100, which is one second after the
/// start of the track in the rate of the grid.  The playhead stands at
/// the frame 132 300, three seconds into the track.
fn studio_with_a_grid() -> DjState {
    let mut state = DjState::without_engine();

    let deck = state.deck_mut(DECK_A).unwrap();
    deck.path = Some(PathBuf::from(TRACK_FILE));
    deck.bpm = 128.0;
    deck.first_beat_frame = Some(44_100);
    deck.sample_rate = RATE;
    deck.position_frames = 132_300;
    deck.total_frames = TRACK_FRAMES;

    state
}

/// The first beat of the grid of deck A.
fn first_beat(state: &DjState) -> Option<u64> {
    state.deck(DECK_A).first_beat_frame
}

// ---------------------------------------------------------------------------
// The downbeat under the playhead
// ---------------------------------------------------------------------------

#[test]
fn the_downbeat_follows_the_playhead() {
    let mut state = studio_with_a_grid();

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_A as usize));

    // The playhead stands two seconds into the track: the first beat of
    // the grid moves there.
    assert_eq!(first_beat(&state), Some(132_300));
}

#[test]
fn the_downbeat_of_the_second_deck_leaves_the_first_deck_alone() {
    let mut state = studio_with_a_grid();

    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.path = Some(PathBuf::from(TRACK_FILE));
        deck.bpm = 128.0;
        deck.first_beat_frame = Some(1_000);
        deck.sample_rate = RATE;
        deck.position_frames = 22_050;
    }

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_B as usize));

    assert_eq!(state.deck(DECK_B).first_beat_frame, Some(22_050));
    assert_eq!(state.deck(DECK_A).first_beat_frame, Some(44_100));
}

#[test]
fn the_downbeat_never_lies_behind_the_end_of_the_track() {
    let mut state = studio_with_a_grid();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        // A playhead behind the end of the track is refused by the
        // engine, but the studio must not write a grid that lies
        // outside of the file either.
        deck.position_frames = TRACK_FRAMES + 5_000;
    }

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_A as usize));

    assert_eq!(first_beat(&state), Some(TRACK_FRAMES - 1));
}

#[test]
fn a_deck_without_a_tempo_says_so_when_the_downbeat_is_set() {
    let mut state = DjState::without_engine();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.path = Some(PathBuf::from(TRACK_FILE));
    }

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_A as usize));

    assert_eq!(first_beat(&state), None);
    let notice = state.last_notice().expect("the studio says why");
    assert!(notice.contains("unknown"), "the notice was: {notice}");
}

#[test]
fn a_deck_without_a_track_says_so_when_the_downbeat_is_set() {
    let mut state = DjState::without_engine();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 128.0;
        deck.sample_rate = RATE;
    }

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_A as usize));

    assert_eq!(first_beat(&state), None);
    let notice = state.last_notice().expect("the studio says why");
    assert!(notice.contains("no track"), "the notice was: {notice}");
}

#[test]
fn the_downbeat_is_stored_as_a_manual_override() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    let mut state = studio_with_library(&library_path, track_id);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.path = Some(PathBuf::from(TRACK_FILE));
        deck.bpm = 128.0;
        deck.first_beat_frame = Some(44_100);
        deck.sample_rate = RATE;
        deck.position_frames = 132_300;
        deck.total_frames = TRACK_FRAMES;
    }

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_A as usize));

    let library = Library::open(&library_path).expect("the library opens");
    let record = library
        .get_beatgrid(track_id)
        .expect("the grid is read")
        .expect("the grid is stored");
    assert_eq!(record.first_beat_frame, 132_300);
    assert_eq!(record.bpm, 128.0);
    assert!(record.manual_override);
    // The hash of the file stays the one of the track, so that the
    // override is dropped together with the detected grid when the file
    // changes.
    assert_eq!(record.content_hash, "hash-of-blue-monday");
}

#[test]
fn the_downbeat_keeps_the_stored_tempo_of_the_track() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    {
        let library = Library::open(&library_path).expect("the library opens");
        library
            .set_beatgrid(&phairdj_library::BeatgridRecord::detected(
                track_id,
                132.0,
                4_410,
                RATE,
                "hash-of-blue-monday",
            ))
            .expect("the grid is stored");
    }

    let mut state = studio_with_library(&library_path, track_id);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.path = Some(PathBuf::from(TRACK_FILE));
        deck.bpm = 132.0;
        deck.first_beat_frame = Some(4_410);
        deck.sample_rate = RATE;
        deck.position_frames = 132_300;
    }

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_A as usize));

    let library = Library::open(&library_path).expect("the library opens");
    let record = library
        .get_beatgrid(track_id)
        .expect("the grid is read")
        .expect("the grid is stored");
    assert_eq!(record.first_beat_frame, 132_300);
    assert_eq!(record.bpm, 132.0);
    assert!(record.manual_override);
}

// ---------------------------------------------------------------------------
// The phase of the deck
// ---------------------------------------------------------------------------

#[test]
fn the_counter_of_the_bars_follows_the_new_downbeat() {
    let mut state = studio_with_a_grid();

    // The playhead stands three seconds into the track; the grid starts
    // one second before it, so the playhead is on the first beat of the
    // second bar.
    let before = deck_beat_position(state.deck(DECK_A), state.sample_rate())
        .expect("the deck has a bar");
    assert_eq!(before.bar_number, 2);
    assert_eq!(before.beat_in_bar, 1);

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_A as usize));

    // The downbeat now stands under the playhead: the first bar starts
    // there.
    let after = deck_beat_position(state.deck(DECK_A), state.sample_rate())
        .expect("the deck has a bar");
    assert_eq!(after.bar_number, 1);
    assert_eq!(after.beat_in_bar, 1);
}

#[test]
fn the_ticks_of_the_waveform_follow_the_new_downbeat() {
    let mut state = studio_with_a_grid();

    let before = beat_tick_times(128.0, first_beat(&state), RATE, 180.0);
    assert!((before[0] - 1.0).abs() < 1e-4, "{before:?}");

    let _ = update(&mut state, DjMessage::SetDownbeat(DECK_A as usize));

    let after = beat_tick_times(128.0, first_beat(&state), RATE, 180.0);
    assert!((after[0] - 3.0).abs() < 1e-4, "{after:?}");
}

// ---------------------------------------------------------------------------
// The fine shift of the grid
// ---------------------------------------------------------------------------

#[test]
fn shifting_the_grid_forward_moves_the_first_beat_later() {
    let mut state = studio_with_a_grid();

    let _ = update(
        &mut state,
        DjMessage::ShiftBeatgrid {
            deck: DECK_A as usize,
            delta_ms: 10,
        },
    );

    // Ten milliseconds at 44 100 frames per second are 441 frames.
    assert_eq!(first_beat(&state), Some(44_541));
}

#[test]
fn shifting_the_grid_backward_moves_the_first_beat_earlier() {
    let mut state = studio_with_a_grid();

    let _ = update(
        &mut state,
        DjMessage::ShiftBeatgrid {
            deck: DECK_A as usize,
            delta_ms: -10,
        },
    );

    assert_eq!(first_beat(&state), Some(43_659));
}

#[test]
fn the_first_beat_never_falls_behind_the_start_of_the_track() {
    let mut state = studio_with_a_grid();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.first_beat_frame = Some(100);
    }

    let _ = update(
        &mut state,
        DjMessage::ShiftBeatgrid {
            deck: DECK_A as usize,
            delta_ms: -10,
        },
    );

    assert_eq!(first_beat(&state), Some(0));
}

#[test]
fn the_first_beat_never_lies_behind_the_end_of_the_track() {
    let mut state = studio_with_a_grid();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.first_beat_frame = Some(TRACK_FRAMES - 100);
    }

    let _ = update(
        &mut state,
        DjMessage::ShiftBeatgrid {
            deck: DECK_A as usize,
            delta_ms: 10,
        },
    );

    assert_eq!(first_beat(&state), Some(TRACK_FRAMES - 1));
}

#[test]
fn a_shifted_grid_is_stored_as_a_manual_override() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    let mut state = studio_with_library(&library_path, track_id);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 128.0;
        deck.first_beat_frame = Some(44_100);
        deck.sample_rate = RATE;
    }

    let _ = update(
        &mut state,
        DjMessage::ShiftBeatgrid {
            deck: DECK_A as usize,
            delta_ms: 10,
        },
    );

    let library = Library::open(&library_path).expect("the library opens");
    let record = library
        .get_beatgrid(track_id)
        .expect("the grid is read")
        .expect("the grid is stored");
    assert_eq!(record.first_beat_frame, 44_541);
    assert_eq!(record.bpm, 128.0);
    assert!(record.manual_override);
}

#[test]
fn a_deck_without_a_beatgrid_says_so() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::ShiftBeatgrid {
            deck: DECK_A as usize,
            delta_ms: 10,
        },
    );

    assert_eq!(first_beat(&state), None);
    let notice = state.last_notice().expect("the studio says why");
    assert!(notice.contains("not known"), "the notice was: {notice}");
}
