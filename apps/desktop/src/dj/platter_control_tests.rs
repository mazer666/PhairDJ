// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/platter_control_tests.rs — the tests of the jog bend and the brake.
//!
//! The bend of the platter belongs to the hand that turns the wheel: it
//! multiplies the speed of the deck without touching the tempo of the
//! user, and it is gone when the hand leaves the wheel.

use super::platter_control::{apply_jog_bend, apply_vinyl_brake, tick_jog_hold, JOG_HOLD_TICKS};
use super::{update, DjMessage, DjState, DECK_A, JOG_BEND_MAX_DEFAULT, JOG_BEND_MIN_DEFAULT};
use phairdj_core::config::PlatterSettings;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

#[test]
fn the_bend_of_the_platter_is_set_on_the_deck() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetJogBend {
            deck: DECK_A,
            bend_ratio: 1.25,
        },
    );

    assert!((state.deck(DECK_A).jog_bend - 1.25).abs() < 1e-5);
}

#[test]
fn the_bend_leaves_the_tempo_of_the_deck_alone() {
    let mut state = headless();

    apply_jog_bend(&mut state, DECK_A, 0.75);

    assert!((state.deck(DECK_A).tempo_ratio - 1.0).abs() < 1e-5);
}

#[test]
fn the_bend_never_leaves_the_range_of_the_engine() {
    let mut state = headless();

    apply_jog_bend(&mut state, DECK_A, 9.0);
    assert!((state.deck(DECK_A).jog_bend - JOG_BEND_MAX_DEFAULT).abs() < 1e-5);

    apply_jog_bend(&mut state, DECK_A, 0.01);
    assert!((state.deck(DECK_A).jog_bend - JOG_BEND_MIN_DEFAULT).abs() < 1e-5);
}

#[test]
fn the_bend_is_held_while_the_hand_is_on_the_platter() {
    let mut state = headless();

    apply_jog_bend(&mut state, DECK_A, 1.25);

    assert_eq!(state.deck(DECK_A).jog_hold_ticks, JOG_HOLD_TICKS);
}

#[test]
fn the_bend_goes_back_to_the_normal_speed_when_the_hand_leaves_the_platter() {
    let mut state = headless();

    apply_jog_bend(&mut state, DECK_A, 1.25);

    // The hand is gone: the messages of the interface stop and the
    // studio puts the deck back to the speed of its tempo slider.
    for _ in 0..=JOG_HOLD_TICKS {
        tick_jog_hold(&mut state);
    }

    assert!((state.deck(DECK_A).jog_bend - 1.0).abs() < 1e-5);
}

#[test]
fn a_bend_that_is_held_is_not_put_back() {
    let mut state = headless();

    apply_jog_bend(&mut state, DECK_A, 1.25);

    for _ in 0..JOG_HOLD_TICKS {
        tick_jog_hold(&mut state);
    }

    assert!((state.deck(DECK_A).jog_bend - 1.25).abs() < 1e-5);
}

#[test]
fn the_vinyl_brake_is_started_on_the_deck() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::VinylBrake(DECK_A));

    assert!(state.deck(DECK_A).vinyl_braking);
}

#[test]
fn the_brake_of_a_deck_is_shown_while_the_ramp_runs() {
    let mut state = headless();

    // The state of the interface is the truth about what the interface
    // asked the engine to do: the ramp runs until the engine says that
    // it is over.
    apply_vinyl_brake(&mut state, DECK_A);

    assert!(state.deck(DECK_A).vinyl_braking);
}

#[test]
fn the_brake_uses_the_length_of_the_ramp_of_the_settings() {
    let mut state = headless();
    state.set_platter_settings(PlatterSettings {
        vinyl_brake_duration_ms: 1200,
        jog_bend_min: JOG_BEND_MIN_DEFAULT,
        jog_bend_max: JOG_BEND_MAX_DEFAULT,
    });

    assert_eq!(state.vinyl_brake_duration_ms(), 1200);
}

#[test]
fn the_bend_stays_inside_the_range_of_the_settings() {
    let mut state = headless();
    state.set_platter_settings(PlatterSettings {
        vinyl_brake_duration_ms: 600,
        jog_bend_min: 0.75,
        jog_bend_max: 1.25,
    });

    apply_jog_bend(&mut state, DECK_A, 9.0);
    assert!((state.deck(DECK_A).jog_bend - 1.25).abs() < 1e-5);

    apply_jog_bend(&mut state, DECK_A, 0.01);
    assert!((state.deck(DECK_A).jog_bend - 0.75).abs() < 1e-5);
}
