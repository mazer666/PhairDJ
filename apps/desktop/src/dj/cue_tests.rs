// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the cue bus of the studio (AUDIO-009).
//!
//! The cue bus is the second monitor mix: it carries the decks whose
//! cue source is selected, taken before the channel fader.  The tests
//! cover the three promises of the bus: the state of the interface
//! follows the button, the commands leave for the engine, and a new
//! track is not cued any more.

use super::*;

use super::mixer_state::{DEFAULT_CUE_GAIN, DEFAULT_CUE_MIX};

/// A track for the tests.
fn track(title: &str) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from(format!("/music/{title}.flac")),
        title: title.to_string(),
        artist: "Artist".to_string(),
        bpm: Some(124.0),
        key: None,
        track_id: None,
        content_hash: None,
        loudness: LoudnessMeasurement::none(),
    }
}

/// The commands of a state, in the order they were dispatched.
fn commands(state: &DjState) -> Vec<EngineCommand> {
    state.dispatched().to_vec()
}

// ---------------------------------------------------------------------------
// The state of the bus
// ---------------------------------------------------------------------------

#[test]
fn a_new_deck_is_not_cued() {
    let state = DjState::without_engine();

    assert!(!state.deck(DECK_A).cue_enabled);
    assert!(!state.deck(DECK_B).cue_enabled);
}

#[test]
fn the_mixer_starts_with_the_neutral_cue_bus() {
    let state = DjState::without_engine();

    assert_eq!(state.mixer().cue_mix, DEFAULT_CUE_MIX);
    assert_eq!(state.mixer().cue_gain, DEFAULT_CUE_GAIN);
}

#[test]
fn the_cue_source_of_a_deck_switches() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::ToggleDeckCue(0));
    assert!(state.deck(DECK_A).cue_enabled);

    let _ = update(&mut state, DjMessage::ToggleDeckCue(0));
    assert!(!state.deck(DECK_A).cue_enabled);
}

#[test]
fn the_cue_sources_of_the_decks_are_independent() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::ToggleDeckCue(0));
    let _ = update(&mut state, DjMessage::ToggleDeckCue(1));

    assert!(state.deck(DECK_A).cue_enabled);
    assert!(state.deck(DECK_B).cue_enabled);

    let _ = update(&mut state, DjMessage::ToggleDeckCue(0));

    assert!(!state.deck(DECK_A).cue_enabled);
    assert!(state.deck(DECK_B).cue_enabled);
}

#[test]
fn a_deck_that_is_not_in_the_studio_is_ignored() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::ToggleDeckCue(7));

    assert!(!state.deck(DECK_A).cue_enabled);
    assert!(!state.deck(DECK_B).cue_enabled);
}

#[test]
fn a_new_track_is_not_cued_any_more() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::ToggleDeckCue(0));
    assert!(state.deck(DECK_A).cue_enabled);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track("Blue Monday"),
        },
    );

    assert!(!state.deck(DECK_A).cue_enabled);
}

// ---------------------------------------------------------------------------
// The bus of the mixer
// ---------------------------------------------------------------------------

#[test]
fn the_blend_of_the_cue_bus_is_limited_to_the_range_of_the_engine() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::SetCueMix(0.25));
    assert_eq!(state.mixer().cue_mix, 0.25);

    let _ = update(&mut state, DjMessage::SetCueMix(2.0));
    assert_eq!(state.mixer().cue_mix, 1.0);

    let _ = update(&mut state, DjMessage::SetCueMix(-1.0));
    assert_eq!(state.mixer().cue_mix, 0.0);
}

#[test]
fn the_gain_of_the_cue_bus_is_limited_to_the_range_of_the_engine() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::SetCueGain(0.5));
    assert_eq!(state.mixer().cue_gain, 0.5);

    let _ = update(&mut state, DjMessage::SetCueGain(9.0));
    assert_eq!(state.mixer().cue_gain, MAX_CUE_GAIN);

    let _ = update(&mut state, DjMessage::SetCueGain(-1.0));
    assert_eq!(state.mixer().cue_gain, 0.0);
}

// ---------------------------------------------------------------------------
// The engine
// ---------------------------------------------------------------------------

#[test]
fn the_cue_source_leaves_for_the_engine() {
    // The studio with the real engine: the commands are only dispatched
    // when the engine runs.
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(&mut state, DjMessage::ToggleDeckCue(0));

    if ready {
        assert_eq!(
            commands(&state),
            vec![EngineCommand::SetDeckCue {
                deck: DECK_A,
                enabled: true,
            }]
        );
    } else {
        assert!(commands(&state).is_empty());
    }
}

#[test]
fn the_cue_bus_of_the_engine_agrees_with_the_interface() {
    let mut state = DjState::new();

    if !state.is_ready() {
        // Without an audio device there is no engine to ask.
        return;
    }

    let _ = update(&mut state, DjMessage::ToggleDeckCue(1));

    let engine = state.engine.clone().expect("the engine must run");
    assert!(engine.is_deck_cue(DECK_B));
    assert!(!engine.is_deck_cue(DECK_A));
}

#[test]
fn the_blend_and_the_gain_of_the_cue_bus_leave_for_the_engine() {
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(&mut state, DjMessage::SetCueMix(0.5));
    let _ = update(&mut state, DjMessage::SetCueGain(1.0));

    if ready {
        assert_eq!(
            commands(&state),
            vec![
                EngineCommand::SetCueMix { value: 0.5 },
                EngineCommand::SetCueGain { value: 1.0 },
            ]
        );
    } else {
        assert!(commands(&state).is_empty());
    }
}

#[test]
fn the_cue_source_of_the_engine_is_released_with_the_track() {
    let mut state = DjState::new();

    if !state.is_ready() {
        return;
    }

    let _ = update(&mut state, DjMessage::ToggleDeckCue(0));

    let engine = state.engine.clone().expect("the engine must run");
    assert!(engine.is_deck_cue(DECK_A));

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track("Blue Monday"),
        },
    );

    assert!(!engine.is_deck_cue(DECK_A));
    assert!(!state.deck(DECK_A).cue_enabled);
}
