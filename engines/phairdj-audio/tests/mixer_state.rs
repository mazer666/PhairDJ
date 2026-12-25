// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mixer_state.rs — Integration test of the mixer state read-back.
//!
//! The test drives the public `phairdj_audio::Engine` API and therefore
//! exercises the whole path: Rust facade → `extern "C"` binding → C++ engine.
//! No mock and no stub is involved; the shared library is linked dynamically
//! by `build.rs`.
//!
//! The engine is created with the default configuration.  On a machine
//! without an audio device the native engine still starts (the output
//! backend is skipped), so the test also runs in a headless sandbox.
//!
//! The mixer state is a property of the deck and not of the material it
//! plays, so the test needs neither a track nor a rendered block.

use phairdj_audio::{BridgeError, DeckMixerState, Engine, EngineConfig, EqBand};

/// The linear gain that corresponds to +10 dB.
const TEN_DB_LINEAR: f32 = 3.162_277_7;

/// The resonance the engine starts with (Butterworth).
const DEFAULT_RESONANCE: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Tolerance of a float comparison (absolute).
const TOLERANCE: f32 = 1.0e-5;

/// Create an engine for the test.
fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("engine creation must succeed")
}

/// The state of a deck of a fresh engine.
fn neutral_state() -> DeckMixerState {
    let engine = engine();
    engine
        .deck_mixer_state(0)
        .expect("a fresh deck must report its state")
}

// ---------------------------------------------------------------------------
// The neutral state
// ---------------------------------------------------------------------------

#[test]
fn a_fresh_deck_reports_the_neutral_state() {
    let state = neutral_state();

    assert_eq!(state.eq_low, 1.0);
    assert_eq!(state.eq_mid, 1.0);
    assert_eq!(state.eq_high, 1.0);
    assert_eq!(state.trim, 1.0);
    assert_eq!(state.fader, 1.0);
    assert_eq!(state.filter, 0.0);
    assert!((state.filter_resonance - DEFAULT_RESONANCE).abs() < TOLERANCE);
    assert_eq!(state.filter_cutoff_hz, 0.0);
    assert_eq!(state.fx_echo_wet, 0.0);
    assert_eq!(state.fx_reverb_wet, 0.0);
    assert_eq!(state.fx_mix, 0.0);
}

#[test]
fn both_decks_are_read_back_separately() {
    let engine = engine();

    engine
        .set_eq_db(0, EqBand::Mid, 6.0)
        .expect("the EQ must accept the value");
    engine
        .set_trim(0, 0.5)
        .expect("the trim must accept the value");
    engine.set_fader(0, 0.25);

    let first = engine
        .deck_mixer_state(0)
        .expect("deck 0 must report its state");
    let second = engine
        .deck_mixer_state(1)
        .expect("deck 1 must report its state");

    // +6 dB is a linear gain of about 2.0.
    assert!((first.eq_mid - 1.995_262_3).abs() < 1.0e-4);
    assert_eq!(first.trim, 0.5);
    assert_eq!(first.fader, 0.25);

    assert_eq!(second.eq_mid, 1.0);
    assert_eq!(second.trim, 1.0);
    assert_eq!(second.fader, 1.0);
}

// ---------------------------------------------------------------------------
// Equaliser
// ---------------------------------------------------------------------------

#[test]
fn the_equaliser_is_read_back_up_to_ten_decibels() {
    let engine = engine();

    engine
        .set_eq_db(0, EqBand::Low, 10.0)
        .expect("the EQ must accept the value");
    engine
        .set_eq_db(0, EqBand::Mid, -12.0)
        .expect("the EQ must accept the value");

    let state = engine
        .deck_mixer_state(0)
        .expect("the deck must report its state");

    assert!((state.eq_low - TEN_DB_LINEAR).abs() < TOLERANCE);
    assert!((state.eq_mid - 0.251_188_6).abs() < TOLERANCE);
    assert_eq!(state.eq_high, 1.0);
}

#[test]
fn a_killed_band_reports_the_gain_it_contributes() {
    let engine = engine();

    engine
        .set_eq_db(0, EqBand::High, 10.0)
        .expect("the EQ must accept the value");
    engine
        .set_eq_kill(0, EqBand::High, true)
        .expect("the kill must be accepted");

    let state = engine
        .deck_mixer_state(0)
        .expect("the deck must report its state");

    assert_eq!(state.eq_high, 0.0);
    assert_eq!(state.eq_low, 1.0);
}

// ---------------------------------------------------------------------------
// Filter
// ---------------------------------------------------------------------------

#[test]
fn the_filter_is_read_back_with_its_cutoff() {
    let engine = engine();

    // Bypassed: no section is active.
    assert_eq!(
        engine.deck_mixer_state(0).expect("state").filter_cutoff_hz,
        0.0
    );

    // Low-pass at the end of its sweep: 50 Hz.
    engine
        .set_filter(0, -1.0)
        .expect("the filter must accept the value");
    let state = engine
        .deck_mixer_state(0)
        .expect("the deck must report its state");
    assert_eq!(state.filter, -1.0);
    assert!((state.filter_cutoff_hz - 50.0).abs() < 0.1);

    // High-pass at the end of its sweep: 20 kHz.
    engine
        .set_filter(0, 1.0)
        .expect("the filter must accept the value");
    let state = engine
        .deck_mixer_state(0)
        .expect("the deck must report its state");
    assert_eq!(state.filter, 1.0);
    assert!((state.filter_cutoff_hz - 20_000.0).abs() < 1.0);
}

#[test]
fn the_resonance_is_read_back() {
    let engine = engine();

    engine
        .set_filter_resonance(0, 8.0)
        .expect("the resonance must accept the value");

    let state = engine
        .deck_mixer_state(0)
        .expect("the deck must report its state");
    assert!((state.filter_resonance - 8.0).abs() < TOLERANCE);
}

// ---------------------------------------------------------------------------
// DJ effects
// ---------------------------------------------------------------------------

#[test]
fn the_effects_are_read_back() {
    let engine = engine();

    engine
        .set_fx_echo(0, 0.4, 0.3, 250.0)
        .expect("the echo must accept the value");
    engine
        .set_fx_reverb(0, 0.7, 0.5)
        .expect("the reverb must accept the value");

    let state = engine
        .deck_mixer_state(0)
        .expect("the deck must report its state");

    assert!((state.fx_echo_wet - 0.4).abs() < TOLERANCE);
    assert!((state.fx_reverb_wet - 0.7).abs() < TOLERANCE);
    // The combined level is the larger of the two wet mixes.
    assert!((state.fx_mix - 0.7).abs() < TOLERANCE);
}

// ---------------------------------------------------------------------------
// Crossfader
// ---------------------------------------------------------------------------

#[test]
fn the_crossfader_is_read_back() {
    let engine = engine();

    // The engine starts in the centre of the travel.
    assert!(
        (engine
            .crossfader()
            .expect("the crossfader must be readable")
            - 0.5)
            .abs()
            < TOLERANCE
    );

    engine.set_crossfader(0.25);
    assert!(
        (engine
            .crossfader()
            .expect("the crossfader must be readable")
            - 0.25)
            .abs()
            < TOLERANCE
    );

    // A value outside the travel is clamped, not refused.
    engine.set_crossfader(2.0);
    assert!(
        (engine
            .crossfader()
            .expect("the crossfader must be readable")
            - 1.0)
            .abs()
            < TOLERANCE
    );
}

// ---------------------------------------------------------------------------
// Refused calls
// ---------------------------------------------------------------------------

#[test]
fn an_invalid_deck_index_is_refused() {
    let engine = engine();

    assert!(matches!(
        engine.deck_mixer_state(9),
        Err(BridgeError::InvalidArg)
    ));
}
