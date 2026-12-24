// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the effects of a deck.
//!
//! They cover the delay of the echo, the state the interface keeps for
//! the two effects and the commands that leave the interface for the
//! engine.
//!
//! Most of the tests run without an engine: the interface must stay
//! consistent even when the machine has no audio device.  The test that
//! reads the commands of the engine only checks them when the engine
//! really runs.

use super::fx::{
    delay_ms_for_division, EchoDivision, ECHO_DELAY_MAX_MS, ECHO_DELAY_MIN_MS,
    ECHO_FALLBACK_DELAY_MS, ECHO_FEEDBACK_MAX, REVERB_DECAY_MAX,
};
use super::*;

use std::path::PathBuf;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// A track with a known tempo for the tests.
fn track(bpm: f32) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from("/music/Echo.flac"),
        title: "Echo".to_string(),
        artist: "Artist".to_string(),
        bpm: Some(bpm),
        key: None,
        track_id: None,
        content_hash: None,
        loudness: LoudnessMeasurement::none(),
    }
}

/// The delay of a quarter beat at 120 BPM, in milliseconds.
const QUARTER_AT_120: f32 = 125.0;

// ---------------------------------------------------------------------------
// The delay of the echo
// ---------------------------------------------------------------------------

#[test]
fn the_delay_of_the_echo_follows_the_tempo_of_the_track() {
    let delay = delay_ms_for_division(120.0, 1.0, EchoDivision::Quarter);

    assert!((delay - QUARTER_AT_120).abs() < 0.01, "{delay}");
}

#[test]
fn the_divisions_of_the_echo_have_their_length() {
    let quarter = delay_ms_for_division(120.0, 1.0, EchoDivision::Quarter);
    let half = delay_ms_for_division(120.0, 1.0, EchoDivision::Half);
    let dotted = delay_ms_for_division(120.0, 1.0, EchoDivision::DottedQuarter);
    let beat = delay_ms_for_division(120.0, 1.0, EchoDivision::OneBeat);

    assert!((half - quarter * 2.0).abs() < 0.01, "{half}");
    assert!((dotted - quarter * 3.0).abs() < 0.01, "{dotted}");
    assert!((beat - quarter * 4.0).abs() < 0.01, "{beat}");
    assert_eq!(EchoDivision::Quarter.beats(), 0.25);
    assert_eq!(EchoDivision::OneBeat.beats(), 1.0);
    assert_eq!(EchoDivision::OneBeat.label(), "1B");
}

#[test]
fn a_faster_deck_shortens_the_delay_of_the_echo() {
    let normal = delay_ms_for_division(120.0, 1.0, EchoDivision::Quarter);
    let faster = delay_ms_for_division(120.0, 1.25, EchoDivision::Quarter);

    assert!((faster - normal / 1.25).abs() < 0.01, "{faster}");
}

#[test]
fn the_delay_of_the_echo_stays_inside_the_range_of_the_engine() {
    let slow = delay_ms_for_division(8.0, 1.0, EchoDivision::OneBeat);
    let fast = delay_ms_for_division(1_000.0, 1.0, EchoDivision::Quarter);

    assert_eq!(slow, ECHO_DELAY_MAX_MS);
    assert_eq!(fast, ECHO_DELAY_MIN_MS);
}

#[test]
fn a_deck_without_a_tempo_uses_the_fallback_delay() {
    assert_eq!(
        delay_ms_for_division(0.0, 1.0, EchoDivision::Quarter),
        ECHO_FALLBACK_DELAY_MS
    );
    assert_eq!(
        delay_ms_for_division(120.0, 0.0, EchoDivision::Quarter),
        ECHO_FALLBACK_DELAY_MS
    );
    assert_eq!(
        delay_ms_for_division(f32::NAN, 1.0, EchoDivision::Quarter),
        ECHO_FALLBACK_DELAY_MS
    );
}

// ---------------------------------------------------------------------------
// The state of the effects
// ---------------------------------------------------------------------------

#[test]
fn a_new_deck_is_dry() {
    let state = headless();
    let deck = state.deck(DECK_A);

    assert_eq!(deck.echo_wet, 0.0);
    assert_eq!(deck.reverb_wet, 0.0);
    assert_eq!(deck.echo_division, EchoDivision::Quarter);
    assert!(!deck.fx_expanded);
    assert!(!deck.fx_is_active());
}

#[test]
fn the_interface_keeps_the_state_of_the_effects() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.45,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxEchoFeedback {
            deck: DECK_A,
            value: 0.6,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxEchoDivision {
            deck: DECK_A,
            division: EchoDivision::DottedQuarter,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxReverbWet {
            deck: DECK_A,
            value: 0.3,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxReverbDecay {
            deck: DECK_A,
            value: 0.8,
        },
    );

    let deck = state.deck(DECK_A);
    assert_eq!(deck.echo_wet, 0.45);
    assert_eq!(deck.echo_feedback, 0.6);
    assert_eq!(deck.echo_division, EchoDivision::DottedQuarter);
    assert_eq!(deck.reverb_wet, 0.3);
    assert_eq!(deck.reverb_decay, 0.8);
    assert!(deck.fx_is_active());
}

#[test]
fn the_effects_stay_inside_their_range() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 4.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxEchoFeedback {
            deck: DECK_A,
            value: 2.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxReverbWet {
            deck: DECK_A,
            value: -1.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxReverbDecay {
            deck: DECK_A,
            value: 1.0,
        },
    );

    let deck = state.deck(DECK_A);
    assert_eq!(deck.echo_wet, 1.0);
    assert_eq!(deck.echo_feedback, ECHO_FEEDBACK_MAX);
    assert_eq!(deck.reverb_wet, 0.0);
    assert_eq!(deck.reverb_decay, REVERB_DECAY_MAX);
}

#[test]
fn the_clear_button_makes_the_deck_dry_and_keeps_the_settings() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.5,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxEchoFeedback {
            deck: DECK_A,
            value: 0.7,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxReverbWet {
            deck: DECK_A,
            value: 0.5,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxReverbDecay {
            deck: DECK_A,
            value: 0.7,
        },
    );
    let _ = update(&mut state, DjMessage::ClearDeckFx { deck: DECK_A });

    let deck = state.deck(DECK_A);
    assert_eq!(deck.echo_wet, 0.0);
    assert_eq!(deck.reverb_wet, 0.0);
    // The sound of the effects stays as it was: the DJ gets it back
    // when the effect is switched on again.
    assert_eq!(deck.echo_feedback, 0.7);
    assert_eq!(deck.reverb_decay, 0.7);
    assert!(!deck.fx_is_active());
}

#[test]
fn the_effect_panel_is_opened_and_closed() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::ToggleFxPanel { deck: DECK_A });
    assert!(state.deck(DECK_A).fx_expanded);

    let _ = update(&mut state, DjMessage::ToggleFxPanel { deck: DECK_A });
    assert!(!state.deck(DECK_A).fx_expanded);
}

// ---------------------------------------------------------------------------
// The tempo and the delay of the echo
// ---------------------------------------------------------------------------

#[test]
fn the_delay_of_the_echo_follows_the_tempo_of_the_deck() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(120.0),
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.5,
        },
    );

    let before = state.deck(DECK_A).echo_delay_ms;
    assert!((before - QUARTER_AT_120).abs() < 0.01, "{before}");

    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 1.25,
        },
    );

    let after = state.deck(DECK_A).echo_delay_ms;
    assert!((after - before / 1.25).abs() < 0.01, "{after}");
}

#[test]
fn the_delay_of_the_echo_follows_the_tempo_of_the_loaded_track() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(120.0),
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.5,
        },
    );

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(60.0),
        },
    );

    let delay = state.deck(DECK_A).echo_delay_ms;
    assert!((delay - 250.0).abs() < 0.01, "{delay}");
}

// ---------------------------------------------------------------------------
// The commands of the engine
// ---------------------------------------------------------------------------

#[test]
fn the_commands_of_the_effects_reach_the_engine() {
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(120.0),
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.5,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxReverbWet {
            deck: DECK_A,
            value: 0.25,
        },
    );

    if !ready {
        // Without an engine nothing is dispatched; the interface keeps
        // its own state.
        assert!(state.dispatched().is_empty());
        return;
    }

    let echo = state
        .dispatched()
        .iter()
        .find(|command| matches!(command, EngineCommand::SetFxEcho { .. }));
    assert!(echo.is_some(), "{:?}", state.dispatched());

    match echo.expect("the echo was dispatched") {
        EngineCommand::SetFxEcho {
            deck,
            wet,
            feedback,
            delay_ms,
        } => {
            assert_eq!(*deck, DECK_A);
            assert_eq!(*wet, 0.5);
            assert!((delay_ms - QUARTER_AT_120).abs() < 0.01, "{delay_ms}");
            // The feedback of the deck is the one the engine got.
            assert!(
                (*feedback - state.deck(DECK_A).echo_feedback).abs() < 0.001,
                "{feedback}"
            );
        }
        other => panic!("the echo was not dispatched: {other:?}"),
    }

    let reverb = state
        .dispatched()
        .iter()
        .find(|command| matches!(command, EngineCommand::SetFxReverb { .. }));
    assert!(reverb.is_some(), "{:?}", state.dispatched());
}

#[test]
fn the_clear_button_tells_the_engine() {
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.5,
        },
    );
    let _ = update(&mut state, DjMessage::ClearDeckFx { deck: DECK_A });

    if !ready {
        assert!(state.dispatched().is_empty());
        return;
    }

    let cleared = state
        .dispatched()
        .iter()
        .any(|command| matches!(command, EngineCommand::ClearFx { deck } if *deck == DECK_A));
    assert!(cleared, "{:?}", state.dispatched());
}

#[test]
fn a_change_of_the_tempo_sends_the_new_delay_to_the_engine() {
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(120.0),
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.5,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 1.25,
        },
    );

    if !ready {
        assert!(state.dispatched().is_empty());
        return;
    }

    let last_delay = state
        .dispatched()
        .iter()
        .rev()
        .find_map(|command| match command {
            EngineCommand::SetFxEcho { delay_ms, .. } => Some(*delay_ms),
            _ => None,
        })
        .expect("the echo was dispatched");

    assert!(
        (last_delay - QUARTER_AT_120 / 1.25).abs() < 0.01,
        "{last_delay}"
    );
}
