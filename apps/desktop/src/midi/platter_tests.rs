// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/platter_tests.rs — the tests of the jog bend and the vinyl brake
//! in the MIDI map.
//!
//! The jog bend is the platter of the controller: a knob that stands from
//! zero to one bends a deck, and the middle of the knob is the normal
//! speed.  The vinyl brake is a button: it brings the deck to a stop.
//! The length of the ramp and the range of the bend are settings of the
//! product, so the targets carry no value of their own.

use phairdj_midi::parse_event;

use crate::dj::{DjMessage, DjState};
use crate::midi::controls::{MidiTarget, TargetGroup};
use crate::midi::dj_message_for;
use crate::midi::map::MidiMap;
use phairdj_core::config::PlatterSettings;

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

/// A studio whose bend reaches further than the shipped limits.
fn studio_with_a_wide_bend() -> DjState {
    let mut state = studio();
    state.set_platter_settings(PlatterSettings {
        vinyl_brake_duration_ms: 600,
        jog_bend_min: 0.25,
        jog_bend_max: 2.0,
    });
    state
}

/// A knob of the controller at a position from zero to one.
fn knob(channel: u8, controller: u8, value: u8) -> phairdj_midi::MidiEvent {
    parse_event(&[0xB0 | (channel - 1), controller, value]).expect("the packet is a control change")
}

#[test]
fn the_jog_bend_of_a_deck_is_learned_from_a_knob() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::JogBend { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&knob(4, 21, 64));

    assert_eq!(learned.map(|(target, _)| target), Some(target));
    assert_eq!(map.armed_target(), None);
}

#[test]
fn the_jog_bend_is_a_continuous_control() {
    let target = MidiTarget::JogBend { deck: 1 };

    assert_eq!(target.label(), "Jog bend B");
    assert!(target.is_continuous());
    assert_eq!(target.deck(), Some(1));
    assert_eq!(target.group(), TargetGroup::DeckB);
}

#[test]
fn the_middle_of_the_knob_is_the_normal_speed() {
    let target = MidiTarget::JogBend { deck: 0 };

    let message = dj_message_for(&studio(), &target, 0.5).expect("the target drives the deck");

    match message {
        DjMessage::SetJogBend { bend_ratio, .. } => {
            assert!((bend_ratio - 1.0).abs() < 1e-5, "the bend was {bend_ratio}")
        }
        other => panic!("the target must bend the deck, not {other:?}"),
    }
}

#[test]
fn the_knob_reaches_the_range_of_the_settings() {
    let target = MidiTarget::JogBend { deck: 0 };
    let studio = studio_with_a_wide_bend();

    let slowest = dj_message_for(&studio, &target, 0.0).expect("the target drives the deck");
    let fastest = dj_message_for(&studio, &target, 1.0).expect("the target drives the deck");

    match (slowest, fastest) {
        (
            DjMessage::SetJogBend {
                bend_ratio: slowest,
                ..
            },
            DjMessage::SetJogBend {
                bend_ratio: fastest,
                ..
            },
        ) => {
            assert!((slowest - 0.25).abs() < 1e-5, "the bend was {slowest}");
            assert!((fastest - 2.0).abs() < 1e-5, "the bend was {fastest}");
        }
        _ => panic!("the target must bend the deck"),
    }
}

#[test]
fn the_vinyl_brake_of_a_deck_is_driven_by_a_key() {
    let target = MidiTarget::VinylBrake { deck: 1 };

    assert_eq!(target.label(), "Vinyl brake B");
    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::VinylBrake(1))
    ));
    // The brake carries no value: the hardware cannot fight with the
    // software over it.
    assert!(!target.is_continuous());
    assert_eq!(target.deck(), Some(1));
    assert_eq!(target.group(), TargetGroup::DeckB);
}

#[test]
fn the_platter_of_both_decks_is_offered_to_the_user() {
    let targets = MidiTarget::all();

    assert!(targets.contains(&MidiTarget::JogBend { deck: 0 }));
    assert!(targets.contains(&MidiTarget::JogBend { deck: 1 }));
    assert!(targets.contains(&MidiTarget::VinylBrake { deck: 0 }));
    assert!(targets.contains(&MidiTarget::VinylBrake { deck: 1 }));
}
