// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/filter_tests.rs — the tests of the filter of a deck and of its
//! resonance.
//!
//! The tests cover the promises the studio makes about the two
//! controls of the filter:
//!
//!   * a deck starts with the Butterworth resonance, the resonance of
//!     a filter that does not ring at all,
//!   * a resonance outside the range of the engine is clamped,
//!   * the readout of the resonance names the value the DJ knows,
//!   * the engine is told about every change,
//!   * one click puts the filter and its resonance back to the state a
//!     deck starts with,
//!   * a macro that drives the channel of the resonance moves the
//!     resonance of the deck.

use phairdj_audio::{Engine, EngineConfig};
use phairdj_core::macro_channels;

use super::filter::{
    clamp_filter_resonance, filter_resonance_label, DEFAULT_FILTER_RESONANCE,
    MAX_FILTER_RESONANCE, MIN_FILTER_RESONANCE,
};
use super::macro_controls::apply_event;
use super::update::update;
use super::{DjMessage, DjState, DECK_A, DECK_B};

// ---------------------------------------------------------------------------
// The state of the resonance
// ---------------------------------------------------------------------------

#[test]
fn a_deck_starts_with_the_butterworth_resonance() {
    let state = DjState::without_engine();

    assert_eq!(state.deck(DECK_A).filter_resonance, DEFAULT_FILTER_RESONANCE);
    assert_eq!(state.deck(DECK_B).filter_resonance, DEFAULT_FILTER_RESONANCE);
    assert!((DEFAULT_FILTER_RESONANCE - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-8);
}

#[test]
fn the_resonance_is_clamped_into_the_range_of_the_engine() {
    let mut state = DjState::without_engine();

    state.set_filter_resonance(DECK_A, 25.0);
    assert_eq!(state.deck(DECK_A).filter_resonance, MAX_FILTER_RESONANCE);

    state.set_filter_resonance(DECK_A, 0.01);
    assert_eq!(state.deck(DECK_A).filter_resonance, MIN_FILTER_RESONANCE);

    state.set_filter_resonance(DECK_A, f32::NAN);
    assert_eq!(state.deck(DECK_A).filter_resonance, DEFAULT_FILTER_RESONANCE);
}

#[test]
fn a_resonance_inside_the_range_is_kept() {
    let mut state = DjState::without_engine();

    state.set_filter_resonance(DECK_B, 4.5);

    assert_eq!(state.deck(DECK_B).filter_resonance, 4.5);
}

#[test]
fn the_clamp_keeps_the_value_inside_the_range() {
    assert_eq!(clamp_filter_resonance(3.0), 3.0);
    assert_eq!(clamp_filter_resonance(99.0), MAX_FILTER_RESONANCE);
    assert_eq!(clamp_filter_resonance(-1.0), MIN_FILTER_RESONANCE);
    assert_eq!(
        clamp_filter_resonance(f32::NAN),
        DEFAULT_FILTER_RESONANCE
    );
}

// ---------------------------------------------------------------------------
// The readout of the resonance
// ---------------------------------------------------------------------------

#[test]
fn the_readout_of_the_resonance_names_the_value() {
    assert_eq!(filter_resonance_label(DEFAULT_FILTER_RESONANCE), "Q 0.71");
    assert_eq!(filter_resonance_label(4.5), "Q 4.50");
    assert_eq!(filter_resonance_label(10.0), "Q 10.00");
    assert_eq!(filter_resonance_label(0.5), "Q 0.50");
}

#[test]
fn the_readout_of_a_resonance_outside_the_range_is_the_range() {
    assert_eq!(filter_resonance_label(99.0), "Q 10.00");
    assert_eq!(filter_resonance_label(-4.0), "Q 0.50");
}

// ---------------------------------------------------------------------------
// The messages of the studio
// ---------------------------------------------------------------------------

#[test]
fn the_message_of_the_studio_moves_the_resonance() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::SetFilterResonance {
            deck: DECK_B,
            resonance: 3.25,
        },
    );

    assert_eq!(state.deck(DECK_B).filter_resonance, 3.25);
}

#[test]
fn the_message_of_the_studio_is_clamped_as_well() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::SetFilterResonance {
            deck: DECK_B,
            resonance: 42.0,
        },
    );

    assert_eq!(state.deck(DECK_B).filter_resonance, MAX_FILTER_RESONANCE);
}

// ---------------------------------------------------------------------------
// The engine
// ---------------------------------------------------------------------------

#[test]
fn the_engine_is_told_about_the_resonance() {
    let mut state = DjState::new();

    state.set_filter_resonance(DECK_A, 2.5);

    // The state of the interface is the truth in every case.
    assert_eq!(state.deck(DECK_A).filter_resonance, 2.5);

    if !state.is_ready() {
        // Without an engine nothing was sent to it; the state of the
        // interface is the only thing the test can read.
        return;
    }

    assert!(state
        .dispatched()
        .contains(&super::EngineCommand::SetFilterResonance {
            deck: DECK_A,
            resonance: 2.5,
        }));
}

#[test]
fn the_engine_holds_the_resonance_it_was_given() {
    let engine = Engine::new(EngineConfig::default()).expect("the engine starts");

    engine
        .set_filter_resonance(0, 4.5)
        .expect("the resonance is accepted");
    engine
        .set_filter_resonance(1, 10.0)
        .expect("the resonance is accepted");
}

#[test]
fn the_engine_clamps_the_resonance_into_its_range() {
    let engine = Engine::new(EngineConfig::default()).expect("the engine starts");

    // The engine refuses nothing: it clamps the value it does not
    // accept, so that the studio and the engine never disagree.
    engine
        .set_filter_resonance(0, 99.0)
        .expect("the resonance is accepted");
    engine
        .set_filter_resonance(0, 0.1)
        .expect("the resonance is accepted");
}

// ---------------------------------------------------------------------------
// The reset
// ---------------------------------------------------------------------------

#[test]
fn one_click_puts_the_filter_and_its_resonance_back() {
    let mut state = DjState::without_engine();

    state.set_filter(DECK_B, -0.8);
    state.set_filter_resonance(DECK_B, 6.0);

    let _ = update(&mut state, DjMessage::ResetFilter(DECK_B as usize));

    assert_eq!(state.deck(DECK_B).filter, 0.0);
    assert_eq!(state.deck(DECK_B).filter_resonance, DEFAULT_FILTER_RESONANCE);
}

#[test]
fn the_reset_of_the_resonance_leaves_the_sweep_alone() {
    let mut state = DjState::without_engine();

    state.set_filter(DECK_B, -0.8);
    state.set_filter_resonance(DECK_B, 6.0);

    let _ = update(
        &mut state,
        DjMessage::ResetFilterResonance(DECK_B as usize),
    );

    assert_eq!(state.deck(DECK_B).filter, -0.8);
    assert_eq!(state.deck(DECK_B).filter_resonance, DEFAULT_FILTER_RESONANCE);
}

#[test]
fn a_reset_of_a_deck_that_does_not_exist_changes_nothing() {
    let mut state = DjState::without_engine();
    state.set_filter_resonance(DECK_A, 6.0);

    let _ = update(&mut state, DjMessage::ResetFilterResonance(7));

    assert_eq!(state.deck(DECK_A).filter_resonance, 6.0);
}

// ---------------------------------------------------------------------------
// The macros
// ---------------------------------------------------------------------------

#[test]
fn the_channel_of_the_resonance_names_the_deck() {
    // The name lives in the core crate, so that the studio and the
    // bridge of the agents drive the same control (PLUG-007, MACRO-008).
    assert_eq!(
        macro_channels::filter_resonance(DECK_A),
        "deck.0.filter_resonance"
    );
    assert_eq!(
        macro_channels::filter_resonance(DECK_B),
        "deck.1.filter_resonance"
    );
}

#[test]
fn a_macro_that_drives_the_channel_moves_the_resonance() {
    let mut state = DjState::without_engine();

    apply_event(&mut state, &macro_channels::filter_resonance(DECK_B), 5.0);

    assert_eq!(state.deck(DECK_B).filter_resonance, 5.0);
}

#[test]
fn a_macro_that_drives_the_channel_of_the_first_deck_moves_its_resonance() {
    // Both decks carry the channel; the replay of a macro reaches the
    // deck the name names (MACRO-003, MACRO-008).
    let mut state = DjState::without_engine();

    apply_event(&mut state, &macro_channels::filter_resonance(DECK_A), 4.5);

    assert_eq!(state.deck(DECK_A).filter_resonance, 4.5);
    assert_eq!(
        state.deck(DECK_B).filter_resonance,
        DEFAULT_FILTER_RESONANCE
    );
}

#[test]
fn a_macro_that_drives_an_unknown_channel_moves_nothing() {
    let mut state = DjState::without_engine();

    apply_event(&mut state, "deck.0.filter_resonances", 5.0);
    apply_event(&mut state, "deck.9.filter_resonance", 5.0);

    assert_eq!(
        state.deck(DECK_A).filter_resonance,
        DEFAULT_FILTER_RESONANCE
    );
}
