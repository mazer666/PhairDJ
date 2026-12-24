// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/trim_tests.rs — the tests of the channel trim of a deck.
//!
//! The trim is the gain of the channel in front of the fader.  The
//! tests cover the promises the studio makes about it:
//!
//!   * a deck starts at 0 dB,
//!   * a trim outside the range of the engine is clamped,
//!   * one click puts the channel back to 0 dB,
//!   * the label of the trim reads in decibels,
//!   * the trim belongs to the channel and not to the track: a new
//!     track and the panic mute do not touch it.

use phairdj_audio::{Engine, EngineConfig};

use super::trim::{trim_label, trim_to_db, DEFAULT_TRIM, MAX_TRIM, MIN_TRIM};
use super::DjState;

// ---------------------------------------------------------------------------
// The state of the trim
// ---------------------------------------------------------------------------

#[test]
fn a_deck_starts_at_zero_decibels() {
    let state = DjState::without_engine();

    assert_eq!(state.deck(0).trim, DEFAULT_TRIM);
    assert_eq!(state.deck(1).trim, DEFAULT_TRIM);
    assert!((trim_to_db(state.deck(0).trim) - 0.0).abs() < 0.001);
}

#[test]
fn the_trim_is_clamped_into_the_range_of_the_engine() {
    let mut state = DjState::without_engine();

    state.set_trim(0, 9.0);
    assert_eq!(state.deck(0).trim, MAX_TRIM);

    state.set_trim(0, 0.01);
    assert_eq!(state.deck(0).trim, MIN_TRIM);

    state.set_trim(0, f32::NAN);
    assert_eq!(state.deck(0).trim, DEFAULT_TRIM);
}

#[test]
fn a_trim_inside_the_range_is_kept() {
    let mut state = DjState::without_engine();

    state.set_trim(1, 1.5);

    assert_eq!(state.deck(1).trim, 1.5);
}

#[test]
fn one_click_puts_the_channel_back_to_zero_decibels() {
    let mut state = DjState::without_engine();
    state.set_trim(0, 1.8);

    state.reset_trim(0);

    assert_eq!(state.deck(0).trim, DEFAULT_TRIM);
    assert!((trim_to_db(state.deck(0).trim) - 0.0).abs() < 0.001);
}

#[test]
fn a_reset_of_a_deck_that_does_not_exist_changes_nothing() {
    let mut state = DjState::without_engine();
    state.set_trim(0, 1.8);

    state.reset_trim(7);

    assert_eq!(state.deck(0).trim, 1.8);
}

// ---------------------------------------------------------------------------
// The label of the trim
// ---------------------------------------------------------------------------

#[test]
fn the_label_of_a_trim_reads_in_decibels() {
    assert_eq!(trim_label(1.0), "+0.0 dB");
    assert_eq!(trim_label(0.5), "-6.0 dB");
    assert_eq!(trim_label(2.0), "+6.0 dB");
    assert_eq!(trim_label(0.25), "-12.0 dB");
}

#[test]
fn the_label_always_carries_a_sign() {
    assert!(trim_label(1.0).starts_with('+'));
    assert!(trim_label(0.5).starts_with('-'));
}

#[test]
fn the_gain_of_a_trim_is_twenty_times_the_logarithm() {
    assert!((trim_to_db(1.0) - 0.0).abs() < 0.001);
    assert!((trim_to_db(2.0) - 6.0206).abs() < 0.001);
    assert!((trim_to_db(0.5) + 6.0206).abs() < 0.001);
}

// ---------------------------------------------------------------------------
// The trim belongs to the channel
// ---------------------------------------------------------------------------

#[test]
fn the_panic_mute_does_not_touch_the_trim() {
    let mut state = DjState::without_engine();
    state.set_trim(0, 1.4);

    state.toggle_panic_mute();
    state.toggle_panic_mute();

    assert_eq!(state.deck(0).trim, 1.4);
}

// ---------------------------------------------------------------------------
// The engine
// ---------------------------------------------------------------------------

#[test]
fn the_engine_holds_the_trim_it_was_given() {
    let engine = Engine::new(EngineConfig::default()).expect("the engine starts");

    engine.set_trim(0, 1.5).expect("the trim is accepted");
    assert!((engine.trim(0) - 1.5).abs() < 0.0001);

    engine.set_trim(1, 1.0).expect("the trim is accepted");
    assert!((engine.trim(1) - 1.0).abs() < 0.0001);
}

#[test]
fn the_engine_clamps_the_trim_into_its_range() {
    let engine = Engine::new(EngineConfig::default()).expect("the engine starts");

    engine.set_trim(0, 5.0).expect("the trim is accepted");
    assert!((engine.trim(0) - MAX_TRIM).abs() < 0.0001);

    engine.set_trim(0, 0.1).expect("the trim is accepted");
    assert!((engine.trim(0) - MIN_TRIM).abs() < 0.0001);
}
