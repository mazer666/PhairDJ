// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/fx_modulation_tests.rs — the tests of the modulated effects of a
//! deck: the flanger and the phaser.
//!
//! The tests cover the promises the studio makes about the two effects
//! of the rack:
//!
//!   * a deck starts with the modulated effects switched off and with
//!     the defaults of the engine,
//!   * a value outside the range of the engine is clamped,
//!   * the engine is told about every change,
//!   * the mix of the rack scales the wet share of the effects,
//!   * the button that clears the rack makes the deck dry and keeps the
//!     settings,
//!   * the pills of the rack switch the effect in front,
//!   * a macro that drives the channel of the wet mix moves the effect
//!     of the deck.

use phairdj_core::macro_channels;

use super::fx::{FxSlot, DEFAULT_REVERB_DECAY};
use super::fx_modulation::{
    FxParameter, DEFAULT_MODULATION_DEPTH, DEFAULT_MODULATION_FEEDBACK, DEFAULT_MODULATION_RATE_HZ,
    MODULATION_FEEDBACK_MAX, MODULATION_RATE_MAX_HZ, MODULATION_RATE_MIN_HZ,
};
use super::macro_controls::apply_event;
use super::update::update;
use super::{DjMessage, DjState, EngineCommand, DECK_A, DECK_B};

// ---------------------------------------------------------------------------
// The state of the effects
// ---------------------------------------------------------------------------

#[test]
fn a_new_deck_has_the_modulated_effects_switched_off() {
    let state = DjState::without_engine();
    let deck = state.deck(DECK_A);

    assert_eq!(deck.flanger_wet, 0.0);
    assert_eq!(deck.phaser_wet, 0.0);
    assert_eq!(deck.flanger_rate_hz, DEFAULT_MODULATION_RATE_HZ);
    assert_eq!(deck.phaser_rate_hz, DEFAULT_MODULATION_RATE_HZ);
    assert_eq!(deck.flanger_depth, DEFAULT_MODULATION_DEPTH);
    assert_eq!(deck.phaser_depth, DEFAULT_MODULATION_DEPTH);
    assert_eq!(deck.flanger_feedback, DEFAULT_MODULATION_FEEDBACK);
    assert_eq!(deck.phaser_feedback, DEFAULT_MODULATION_FEEDBACK);
}

#[test]
fn the_rack_starts_with_the_echo_in_front() {
    let state = DjState::without_engine();

    assert_eq!(state.deck(DECK_A).selected_fx_slot, FxSlot::Echo);
}

#[test]
fn the_pills_switch_the_effect_in_front() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::SelectFxSlot {
            deck: DECK_A,
            slot: FxSlot::Flanger,
        },
    );
    assert_eq!(state.deck(DECK_A).selected_fx_slot, FxSlot::Flanger);

    let _ = update(
        &mut state,
        DjMessage::SelectFxSlot {
            deck: DECK_B,
            slot: FxSlot::Phaser,
        },
    );
    assert_eq!(state.deck(DECK_B).selected_fx_slot, FxSlot::Phaser);
    // The other deck keeps its own slot.
    assert_eq!(state.deck(DECK_A).selected_fx_slot, FxSlot::Flanger);
}

#[test]
fn the_interface_keeps_the_state_of_the_flanger() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerWet,
            value: 0.4,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerRate,
            value: 2.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerDepth,
            value: 0.7,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerFeedback,
            value: 0.3,
        },
    );

    let deck = state.deck(DECK_A);
    assert_eq!(deck.flanger_wet, 0.4);
    assert_eq!(deck.flanger_rate_hz, 2.0);
    assert_eq!(deck.flanger_depth, 0.7);
    assert_eq!(deck.flanger_feedback, 0.3);
    assert!(deck.fx_is_active());
}

#[test]
fn the_interface_keeps_the_state_of_the_phaser() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_B,
            parameter: FxParameter::PhaserWet,
            value: 0.6,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_B,
            parameter: FxParameter::PhaserRate,
            value: 1.5,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_B,
            parameter: FxParameter::PhaserDepth,
            value: 0.25,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_B,
            parameter: FxParameter::PhaserFeedback,
            value: 0.8,
        },
    );

    let deck = state.deck(DECK_B);
    assert_eq!(deck.phaser_wet, 0.6);
    assert_eq!(deck.phaser_rate_hz, 1.5);
    assert_eq!(deck.phaser_depth, 0.25);
    assert_eq!(deck.phaser_feedback, 0.8);
}

#[test]
fn the_effects_stay_inside_the_range_of_the_engine() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerWet,
            value: 4.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerRate,
            value: 100.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerDepth,
            value: -1.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerFeedback,
            value: 2.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::PhaserWet,
            value: -0.5,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::PhaserRate,
            value: 0.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::PhaserFeedback,
            value: 1.0,
        },
    );

    let deck = state.deck(DECK_A);
    assert_eq!(deck.flanger_wet, 1.0);
    assert_eq!(deck.flanger_rate_hz, MODULATION_RATE_MAX_HZ);
    assert_eq!(deck.flanger_depth, 0.0);
    assert_eq!(deck.flanger_feedback, MODULATION_FEEDBACK_MAX);
    assert_eq!(deck.phaser_wet, 0.0);
    assert_eq!(deck.phaser_rate_hz, MODULATION_RATE_MIN_HZ);
    assert_eq!(deck.phaser_feedback, MODULATION_FEEDBACK_MAX);
}

#[test]
fn the_mix_of_the_rack_scales_the_wet_share_of_the_effects() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerWet,
            value: 0.8,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::PhaserWet,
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
    assert_eq!(deck.flanger_wet, 0.8);
    assert!((deck.fx_wet(deck.flanger_wet) - 0.4).abs() < 0.001);
    assert!((deck.fx_wet(deck.phaser_wet) - 0.25).abs() < 0.001);
}

#[test]
fn the_clear_button_makes_the_deck_dry_and_keeps_the_settings() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerWet,
            value: 0.7,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerRate,
            value: 3.0,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::PhaserWet,
            value: 0.5,
        },
    );
    let _ = update(&mut state, DjMessage::ClearDeckFx { deck: DECK_A });

    let deck = state.deck(DECK_A);
    assert_eq!(deck.flanger_wet, 0.0);
    assert_eq!(deck.phaser_wet, 0.0);
    // The sound of the effects stays as it was.
    assert_eq!(deck.flanger_rate_hz, 3.0);
    assert!(!deck.fx_is_active());
}

#[test]
fn the_other_effects_of_the_rack_keep_their_settings() {
    let mut state = DjState::without_engine();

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
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerWet,
            value: 0.75,
        },
    );

    let deck = state.deck(DECK_A);
    assert_eq!(deck.echo_wet, 0.5);
    assert_eq!(deck.reverb_wet, 0.25);
    assert_eq!(deck.flanger_wet, 0.75);
    assert_eq!(deck.reverb_decay, DEFAULT_REVERB_DECAY);
}

// ---------------------------------------------------------------------------
// The commands of the engine
// ---------------------------------------------------------------------------

#[test]
fn the_commands_of_the_modulated_effects_reach_the_engine() {
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::FlangerWet,
            value: 0.5,
        },
    );
    let _ = update(
        &mut state,
        DjMessage::SetFxParameter {
            deck: DECK_A,
            parameter: FxParameter::PhaserWet,
            value: 0.25,
        },
    );

    if !ready {
        // Without an engine nothing is dispatched; the interface keeps
        // its own state.
        assert!(state.dispatched().is_empty());
        return;
    }

    let flanger = state
        .dispatched()
        .iter()
        .find(|command| matches!(command, EngineCommand::SetFxFlanger { .. }));
    assert!(flanger.is_some(), "{:?}", state.dispatched());

    match flanger.expect("the flanger was dispatched") {
        EngineCommand::SetFxFlanger {
            deck,
            wet,
            rate_hz,
            depth,
            feedback,
        } => {
            assert_eq!(*deck, DECK_A);
            assert_eq!(*wet, 0.5);
            assert_eq!(*rate_hz, DEFAULT_MODULATION_RATE_HZ);
            assert_eq!(*depth, DEFAULT_MODULATION_DEPTH);
            assert_eq!(*feedback, DEFAULT_MODULATION_FEEDBACK);
        }
        other => panic!("the flanger was not dispatched: {other:?}"),
    }

    let phaser = state
        .dispatched()
        .iter()
        .find(|command| matches!(command, EngineCommand::SetFxPhaser { .. }));
    assert!(phaser.is_some(), "{:?}", state.dispatched());
}

// ---------------------------------------------------------------------------
// The macros
// ---------------------------------------------------------------------------

#[test]
fn a_macro_that_drives_the_channel_moves_the_flanger() {
    let mut state = DjState::without_engine();

    apply_event(&mut state, &macro_channels::flanger_wet(DECK_B), 0.45);

    assert_eq!(state.deck(DECK_B).flanger_wet, 0.45);
    assert_eq!(state.deck(DECK_A).flanger_wet, 0.0);
}

#[test]
fn a_macro_that_drives_the_channel_moves_the_phaser() {
    let mut state = DjState::without_engine();

    apply_event(&mut state, &macro_channels::phaser_wet(DECK_A), 0.2);

    assert_eq!(state.deck(DECK_A).phaser_wet, 0.2);
}
