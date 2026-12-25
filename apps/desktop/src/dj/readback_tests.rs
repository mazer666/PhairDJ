// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/readback_tests.rs — the tests of the read-back of the decks.
//!
//! The engine owns the truth of a deck: its playhead, its transport,
//! the loop that runs on it, the hidden playhead of the slip mode and
//! the strip of its mixer.  The tests hand over snapshots that were
//! written by hand, so that the behaviour of the studio can be checked
//! without an audio device.
//!
//! The tests of the studio itself live in `readback_studio_tests`.

use phairdj_audio::{Engine, EngineConfig, EqBand};

use super::readback::DeckTelemetry;
use super::readback_support::{deck, headless, neutral_mixer, running, TEN_DB_LINEAR};
use super::*;

// ---------------------------------------------------------------------------
// The decks
// ---------------------------------------------------------------------------

#[test]
fn the_read_back_applies_the_playhead_and_the_transport_of_the_deck() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        44_100 * 12,
        true,
        StereoLevels { left: 0.4, right: 0.2 },
        None,
        false,
        0,
    );

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.deck(DECK_A).position_frames, 44_100 * 12);
    assert!(state.deck(DECK_A).playing);
    assert_eq!(
        state.deck(DECK_A).levels,
        StereoLevels { left: 0.4, right: 0.2 }
    );
}

#[test]
fn the_decks_keep_their_own_truth() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(1_000, true, StereoLevels::SILENT, None, false, 0);
    snapshot.decks[1] = deck(2_000, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.deck(DECK_A).position_frames, 1_000);
    assert!(state.deck(DECK_A).playing);
    assert_eq!(state.deck(DECK_B).position_frames, 2_000);
    assert!(!state.deck(DECK_B).playing);
}

#[test]
fn a_loop_that_the_engine_holds_runs_on_the_deck() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        0,
        false,
        StereoLevels::SILENT,
        Some((44_100, 88_200)),
        false,
        0,
    );

    state.sync_from_engine_snapshot(&snapshot);

    assert!(state.deck(DECK_A).loop_enabled);
    assert_eq!(state.deck(DECK_A).loop_region, Some((44_100, 88_200)));
    assert_eq!(state.deck(DECK_B).loop_region, None);
    assert!(!state.deck(DECK_B).loop_enabled);
}

#[test]
fn a_loop_that_the_engine_dropped_is_gone_from_the_deck() {
    let mut state = headless();

    state.deck_mut(DECK_A).unwrap().loop_enabled = true;
    state.deck_mut(DECK_A).unwrap().loop_region = Some((44_100, 88_200));
    state.deck_mut(DECK_A).unwrap().beat_roll_beats = Some(1.0);

    let mut snapshot = running();
    snapshot.decks[0] = deck(0, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert!(!state.deck(DECK_A).loop_enabled);
    assert_eq!(state.deck(DECK_A).loop_region, None);
    assert_eq!(
        state.deck(DECK_A).beat_roll_beats, None,
        "a beat-roll runs on a loop of the engine"
    );
}

// ---------------------------------------------------------------------------
// The slip mode
// ---------------------------------------------------------------------------

#[test]
fn the_hidden_playhead_follows_the_engine_while_the_slip_mode_runs() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        44_100,
        true,
        StereoLevels::SILENT,
        None,
        true,
        44_100 * 31,
    );

    state.sync_from_engine_snapshot(&snapshot);

    assert!(state.deck(DECK_A).slip_enabled);
    assert_eq!(state.deck(DECK_A).slip_frame, 44_100 * 31);
}

#[test]
fn the_slip_mode_of_the_deck_follows_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    state.deck_mut(DECK_A).unwrap().slip_enabled = true;

    snapshot.decks[0] = deck(0, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert!(
        !state.deck(DECK_A).slip_enabled,
        "the engine is the one that knows whether the slip mode runs"
    );
}

#[test]
fn a_deck_without_the_slip_mode_keeps_the_playhead_of_its_last_roll() {
    let mut state = headless();
    let mut snapshot = running();

    state.deck_mut(DECK_A).unwrap().slip_frame = 44_100 * 31;

    snapshot.decks[0] = deck(0, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(
        state.deck(DECK_A).slip_frame,
        44_100 * 31,
        "the hidden playhead of a roll that is over stays readable"
    );
}

// ---------------------------------------------------------------------------
// The mixer strip
// ---------------------------------------------------------------------------

#[test]
fn the_mixer_strip_of_the_engine_is_applied_to_the_deck() {
    let mut state = headless();
    let mut snapshot = running();

    let mut mixer = neutral_mixer();
    mixer.eq_low = TEN_DB_LINEAR;
    mixer.trim = 1.5;
    mixer.fader = 0.4;
    mixer.filter = -0.5;
    mixer.filter_resonance = 2.5;
    mixer.filter_cutoff_hz = 1_000.0;

    snapshot.decks[0] = DeckTelemetry {
        mixer: Some(mixer),
        ..deck(0, false, StereoLevels::SILENT, None, false, 0)
    };

    state.sync_from_engine_snapshot(&snapshot);

    let deck = state.deck(DECK_A);
    assert!((deck.eq_low - TEN_DB_LINEAR).abs() < 1.0e-5);
    assert_eq!(deck.trim, 1.5);
    assert_eq!(deck.fader, 0.4);
    assert_eq!(deck.filter, -0.5);
    assert_eq!(deck.filter_resonance, 2.5);
    assert_eq!(
        deck.filter_cutoff_hz,
        Some(1_000.0),
        "the corner frequency comes from the engine"
    );
}

#[test]
fn the_equaliser_of_the_deck_shows_the_gain_of_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    let mut mixer = neutral_mixer();
    mixer.eq_low = TEN_DB_LINEAR;

    snapshot.decks[0] = DeckTelemetry {
        mixer: Some(mixer),
        ..deck(0, false, StereoLevels::SILENT, None, false, 0)
    };

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(
        eq_gain_label(state.deck(DECK_A).eq_low),
        "+10.0 dB",
        "the readout speaks the unit of the booth"
    );
}

#[test]
fn the_filter_of_the_deck_reads_the_corner_frequency_of_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    let mut mixer = neutral_mixer();
    mixer.filter = -0.5;
    mixer.filter_cutoff_hz = 1_000.0;

    snapshot.decks[0] = DeckTelemetry {
        mixer: Some(mixer),
        ..deck(0, false, StereoLevels::SILENT, None, false, 0)
    };

    state.sync_from_engine_snapshot(&snapshot);

    let deck = state.deck(DECK_A);
    assert_eq!(
        filter_readout(deck.filter, deck.filter_cutoff_hz),
        "LPF 1.0kHz"
    );
}

#[test]
fn a_killed_band_keeps_the_gain_the_user_set() {
    let mut state = headless();
    let mut snapshot = running();

    // The engine reports the gain a killed band contributes: zero.
    let mut mixer = neutral_mixer();
    mixer.eq_mid = 0.0;

    snapshot.decks[0] = DeckTelemetry {
        mixer: Some(mixer),
        ..deck(0, false, StereoLevels::SILENT, None, false, 0)
    };

    state.deck_mut(DECK_A).unwrap().eq_kill = [false, true, false];
    state.deck_mut(DECK_A).unwrap().eq_mid = 1.5;

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(
        state.deck(DECK_A).eq_mid, 1.5,
        "the engine restores the gain when the kill is released"
    );
}

#[test]
fn the_wet_share_of_the_effects_follows_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    let mut mixer = neutral_mixer();
    mixer.fx_echo_wet = 0.2;
    mixer.fx_reverb_wet = 0.1;
    mixer.fx_flanger_wet = 0.15;
    mixer.fx_phaser_wet = 0.05;
    mixer.fx_mix = 0.2;

    snapshot.decks[0] = DeckTelemetry {
        mixer: Some(mixer),
        ..deck(0, false, StereoLevels::SILENT, None, false, 0)
    };

    // The rack of the deck is half open: the engine hears the wet share
    // of the effects scaled by the mix of the rack.
    state.deck_mut(DECK_A).unwrap().fx_mix = 0.5;
    state.deck_mut(DECK_A).unwrap().echo_wet = 0.4;
    state.deck_mut(DECK_A).unwrap().reverb_wet = 0.2;

    state.sync_from_engine_snapshot(&snapshot);

    assert!(
        (state.deck(DECK_A).echo_wet - 0.4).abs() < 1.0e-5,
        "the slider shows the value that produces the sound of the engine"
    );
    assert!((state.deck(DECK_A).reverb_wet - 0.2).abs() < 1.0e-5);
}

#[test]
fn the_wet_share_of_the_modulated_effects_follows_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    let mut mixer = neutral_mixer();
    mixer.fx_flanger_wet = 0.15;
    mixer.fx_phaser_wet = 0.05;

    snapshot.decks[0] = DeckTelemetry {
        mixer: Some(mixer),
        ..deck(0, false, StereoLevels::SILENT, None, false, 0)
    };

    state.deck_mut(DECK_A).unwrap().fx_mix = 0.5;
    state.deck_mut(DECK_A).unwrap().flanger_wet = 0.3;
    state.deck_mut(DECK_A).unwrap().phaser_wet = 0.1;

    state.sync_from_engine_snapshot(&snapshot);

    assert!(
        (state.deck(DECK_A).flanger_wet - 0.3).abs() < 1.0e-5,
        "the slider shows the value that produces the sound of the engine"
    );
    assert!((state.deck(DECK_A).phaser_wet - 0.1).abs() < 1.0e-5);
}

#[test]
fn the_crossfader_of_the_engine_is_applied_to_the_mixer() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.crossfader = Some(0.75);

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.mixer().crossfader, 0.75);
}

// ---------------------------------------------------------------------------
// The real engine
// ---------------------------------------------------------------------------

#[test]
fn the_deck_follows_the_engine_that_is_driven_directly() {
    // The engine needs an audio device.  On a machine without one the
    // studio must still start; the check below then proves that the
    // degradation is graceful.
    let Ok(engine) = Engine::new(EngineConfig::default()) else {
        let state = headless();
        assert!(!state.is_ready());
        return;
    };

    let engine = Arc::new(engine);

    // The engine is driven directly, without the studio in between.
    engine
        .set_eq(DECK_A, EqBand::Low, TEN_DB_LINEAR)
        .expect("the equaliser must accept the gain");
    engine
        .set_filter(DECK_A, -0.5)
        .expect("the filter must accept the value");
    engine.set_crossfader(0.75);

    let mut state = headless();
    state.engine = Some(engine);
    state.sync_from_engine();

    let deck = state.deck(DECK_A);

    assert!(
        (deck.eq_low - TEN_DB_LINEAR).abs() < 1.0e-4,
        "the gain of the engine is the gain of the deck"
    );
    assert_eq!(eq_gain_label(deck.eq_low), "+10.0 dB");
    assert_eq!(deck.filter, -0.5);
    assert_eq!(
        deck.filter_cutoff_hz,
        Some(1_000.0),
        "the corner frequency of the engine is the one the readout shows"
    );
    assert_eq!(
        filter_readout(deck.filter, deck.filter_cutoff_hz),
        "LPF 1.0kHz"
    );
    assert_eq!(state.mixer().crossfader, 0.75);
}
