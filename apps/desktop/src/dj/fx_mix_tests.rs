// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/fx_mix_tests.rs — the tests of the wet/dry mix of the effect rack.
//!
//! The mix scales the wet share of both effects of a deck: at zero the
//! deck is dry, at one the effects are as wet as their own wet mix
//! says.  The tests cover the state the interface keeps and the wet
//! share the engine hears.
//!
//! The tests run without an engine: the interface must stay consistent
//! even when the machine has no audio device.  The test that reads the
//! commands of the engine only checks them when the engine really runs.

use super::*;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

// ---------------------------------------------------------------------------
// The mix of the rack
// ---------------------------------------------------------------------------

#[test]
fn a_new_deck_has_its_rack_fully_open() {
    let state = headless();

    assert_eq!(state.deck(DECK_A).fx_mix, 1.0);
}

#[test]
fn the_mix_of_the_rack_scales_the_wet_share_of_the_effects() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.8,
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
        DjMessage::SetFxMix {
            deck: DECK_A,
            value: 0.5,
        },
    );

    let deck = state.deck(DECK_A);

    // The wet mixes of the effects stay as they are: the mix scales
    // what the engine hears, it does not replace the setting.
    assert_eq!(deck.echo_wet, 0.8);
    assert_eq!(deck.reverb_wet, 0.5);
    assert_eq!(deck.fx_mix, 0.5);
    assert!((deck.fx_wet(deck.echo_wet) - 0.4).abs() < 0.0001);
    assert!((deck.fx_wet(deck.reverb_wet) - 0.25).abs() < 0.0001);
}

#[test]
fn a_closed_rack_makes_the_deck_dry() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.8,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxMix {
            deck: DECK_A,
            value: 0.0,
        },
    );

    let deck = state.deck(DECK_A);
    assert_eq!(deck.fx_wet(deck.echo_wet), 0.0);
    assert!(!deck.fx_is_active());
}

#[test]
fn the_mix_of_the_rack_stays_inside_its_range() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetFxMix {
            deck: DECK_A,
            value: 4.0,
        },
    );
    assert_eq!(state.deck(DECK_A).fx_mix, 1.0);

    let _ = update(
        &mut state,
        DjMessage::SetFxMix {
            deck: DECK_A,
            value: -2.0,
        },
    );
    assert_eq!(state.deck(DECK_A).fx_mix, 0.0);
}

#[test]
fn the_mix_of_the_rack_is_sent_to_the_engine() {
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(
        &mut state,
        DjMessage::SetFxEchoWet {
            deck: DECK_A,
            value: 0.5,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxMix {
            deck: DECK_A,
            value: 0.5,
        },
    );

    if !ready {
        assert!(state.dispatched().is_empty());
        return;
    }

    let last_wet = state
        .dispatched()
        .iter()
        .rev()
        .find_map(|command| match command {
            EngineCommand::SetFxEcho { wet, .. } => Some(*wet),
            _ => None,
        })
        .expect("the echo was dispatched");

    assert!((last_wet - 0.25).abs() < 0.0001, "{last_wet}");
}
