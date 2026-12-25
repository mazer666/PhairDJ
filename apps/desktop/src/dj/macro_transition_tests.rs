// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! The tests of the built-in transitions and of the clock of a replay.
//!
//! They cover the two promises the new part of the macro engine makes:
//!
//!   * a built-in transition drives the very controls the DJ drives,
//!     with one click (MACRO-005),
//!   * a running replay follows the playhead of the deck it is
//!     anchored to and not the wall clock of the machine, so that a
//!     late tick, a busy machine or a moved pitch fader cannot take
//!     the macro off the beat (MACRO-004).

use super::*;
use phairdj_core::macro_channels;
use phairdj_macros::TransitionMode;

/// The tempo of the decks of the tests.
const BPM: f32 = 120.0;

/// The number of frames of a number of beats at the tempo of the
/// tests.
fn frames_of_beats(beats: f32, sample_rate: u32) -> u64 {
    let seconds = beats * 60.0 / BPM;
    (seconds * sample_rate as f32) as u64
}

/// A studio with a track on both decks, deck A playing.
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
        }
    }

    if let Some(slot) = state.deck_mut(DECK_A) {
        slot.playing = true;
    }

    state
}

/// Move the playhead of deck A and let the studio tick.
fn advance(state: &mut DjState, frames: u64) {
    if let Some(slot) = state.deck_mut(DECK_A) {
        slot.position_frames = frames;
    }
    let _ = update(state, DjMessage::Tick);
}

#[test]
fn the_transition_channels_are_the_channels_of_the_studio() {
    // The names of the built-in transitions are the names of the curated
    // channel set of the core crate, which the studio and the bridge of
    // the agents share (MACRO-008).
    assert_eq!(
        phairdj_macros::transition::CHANNEL_CROSSFADER,
        macro_channels::CROSSFADER
    );
    assert_eq!(
        phairdj_macros::transition::eq_low_channel(0),
        macro_channels::eq_band(0, 0)
    );
    assert_eq!(
        phairdj_macros::transition::eq_low_channel(1),
        macro_channels::eq_band(1, 0)
    );
    assert_eq!(
        phairdj_macros::transition::echo_wet_channel(0),
        macro_channels::echo_wet(0)
    );
}

#[test]
fn a_click_starts_a_transition() {
    let mut state = studio();

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::SmoothBlend,
            target_deck: DECK_B,
        },
    );

    assert!(state.macros().is_replaying());
    assert_eq!(state.macros().replay_name(), Some("Smooth Blend"));
}

#[test]
fn the_blend_sweeps_the_crossfader_to_the_target_deck() {
    let mut state = studio();
    let rate = state.sample_rate();

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::SmoothBlend,
            target_deck: DECK_B,
        },
    );

    // Sixteen beats later the crossfader stands at the target deck.
    advance(&mut state, frames_of_beats(16.0, rate));

    assert!(
        (state.mixer().crossfader - 1.0).abs() < 1.0e-5,
        "unexpected crossfader: {}",
        state.mixer().crossfader
    );
}

#[test]
fn the_blend_reaches_the_other_deck_when_the_first_one_is_the_target() {
    let mut state = studio();
    let rate = state.sample_rate();

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::SmoothBlend,
            target_deck: DECK_A,
        },
    );

    advance(&mut state, frames_of_beats(16.0, rate));

    assert!(
        (state.mixer().crossfader - 0.0).abs() < 1.0e-5,
        "unexpected crossfader: {}",
        state.mixer().crossfader
    );
}

#[test]
fn the_bass_swap_moves_the_low_bands_of_both_decks() {
    let mut state = studio();
    let rate = state.sample_rate();

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::EqBassSwap,
            target_deck: DECK_B,
        },
    );

    advance(&mut state, frames_of_beats(16.0, rate));

    // Deck A leaves: its low band is gone, the low band of deck B is
    // full.
    assert!((state.deck(DECK_A).eq_low - 0.0).abs() < 1.0e-5);
    assert!((state.deck(DECK_B).eq_low - 1.0).abs() < 1.0e-5);
}

#[test]
fn the_echo_out_opens_the_echo_of_the_outgoing_deck() {
    let mut state = studio();
    let rate = state.sample_rate();

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::EchoOut,
            target_deck: DECK_B,
        },
    );

    // The echo of the outgoing deck is at its top after four beats.
    advance(&mut state, frames_of_beats(4.0, rate));
    assert!(
        (state.deck(DECK_A).echo_wet - 1.0).abs() < 1.0e-5,
        "unexpected echo: {}",
        state.deck(DECK_A).echo_wet
    );

    // And closed again after eight beats.
    advance(&mut state, frames_of_beats(8.0, rate));
    assert!((state.deck(DECK_A).echo_wet - 0.0).abs() < 1.0e-5);
}

#[test]
fn the_replay_follows_the_playhead_and_not_the_clock_of_the_machine() {
    let mut state = studio();
    let rate = state.sample_rate();

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::SmoothBlend,
            target_deck: DECK_B,
        },
    );

    // Four beats of the deck: a quarter of the sweep.
    advance(&mut state, frames_of_beats(4.0, rate));
    assert!(
        (state.mixer().crossfader - 0.25).abs() < 1.0e-5,
        "unexpected crossfader: {}",
        state.mixer().crossfader
    );

    // A tick without a movement of the playhead changes nothing: the
    // length of the tick of the machine is not the clock of the macro.
    advance(&mut state, frames_of_beats(4.0, rate));
    assert!(
        (state.mixer().crossfader - 0.25).abs() < 1.0e-5,
        "unexpected crossfader: {}",
        state.mixer().crossfader
    );
}

#[test]
fn the_replay_follows_the_deck_when_it_changes_its_tempo() {
    let mut state = studio();
    let rate = state.sample_rate();

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::SmoothBlend,
            target_deck: DECK_B,
        },
    );

    advance(&mut state, frames_of_beats(4.0, rate));
    assert!((state.mixer().crossfader - 0.25).abs() < 1.0e-5);

    // The deck plays a tenth faster: the same frames are more beats
    // now, and the macro follows the deck onto its new grid.
    if let Some(slot) = state.deck_mut(DECK_A) {
        slot.tempo_ratio = 1.5;
    }
    advance(&mut state, frames_of_beats(4.0, rate));
    assert!(
        (state.mixer().crossfader - 0.375).abs() < 1.0e-5,
        "unexpected crossfader: {}",
        state.mixer().crossfader
    );
}

#[test]
fn a_deck_that_stops_leaves_the_replay_where_it_is() {
    let mut state = studio();
    let rate = state.sample_rate();

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::SmoothBlend,
            target_deck: DECK_B,
        },
    );

    advance(&mut state, frames_of_beats(4.0, rate));

    // The deck stops: the playhead no longer carries the macro, and
    // the wall clock of the machine takes over — which does not move
    // the macro in a tick.
    if let Some(slot) = state.deck_mut(DECK_A) {
        slot.playing = false;
    }
    advance(&mut state, frames_of_beats(16.0, rate));

    assert!(
        (state.mixer().crossfader - 0.25).abs() < 1.0e-5,
        "unexpected crossfader: {}",
        state.mixer().crossfader
    );
}

#[test]
fn a_transition_without_a_tempo_is_refused() {
    let mut state = studio();

    for deck in [DECK_A, DECK_B] {
        if let Some(slot) = state.deck_mut(deck) {
            slot.bpm = 0.0;
        }
    }

    let _ = update(
        &mut state,
        DjMessage::StartTransitionMacro {
            mode: TransitionMode::SmoothBlend,
            target_deck: DECK_B,
        },
    );

    assert!(!state.macros().is_replaying());
    assert!(state.last_error().is_some());
}
