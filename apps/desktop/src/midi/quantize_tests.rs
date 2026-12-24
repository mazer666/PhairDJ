// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/quantize_tests.rs — the tests of the quantize mode of a deck in
//! the MIDI map.
//!
//! The target of the quantize mode is a button: a controller learns it
//! from a key and the key switches the mode of the deck on and off
//! again (DECK-003, DECK-004).

use phairdj_midi::parse_event;

use crate::dj::{DjMessage, DjState};
use crate::midi::binding::MidiBinding;
use crate::midi::controls::{MidiTarget, TargetGroup};
use crate::midi::dj_message_for;
use crate::midi::map::MidiMap;

/// A key press of the controller.
fn note_on(channel: u8, note: u8) -> phairdj_midi::MidiEvent {
    parse_event(&[0x90 | (channel - 1), note, 0x7F]).expect("the packet is a note on")
}

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

#[test]
fn the_quantize_mode_of_a_deck_is_learned_from_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::QuantizeToggle { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(4, 63));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 4,
                note: 63
            }
        ))
    );
    assert_eq!(map.armed_target(), None);
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::Note {
            channel: 4,
            note: 63
        })
    );
}

#[test]
fn the_quantize_mode_of_a_deck_is_driven_by_a_key() {
    let target = MidiTarget::QuantizeToggle { deck: 1 };

    assert_eq!(target.label(), "Quantize B");
    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::ToggleQuantize { deck: 1 })
    ));
    // The mode carries no value: the hardware cannot fight with the
    // software over it.
    assert!(!target.is_continuous());
    assert_eq!(target.deck(), Some(1));
    assert_eq!(target.group(), TargetGroup::CuesAndFx);
}

#[test]
fn the_quantize_mode_of_every_deck_is_offered_to_the_user() {
    let targets = MidiTarget::all();

    assert!(targets.contains(&MidiTarget::QuantizeToggle { deck: 0 }));
    assert!(targets.contains(&MidiTarget::QuantizeToggle { deck: 1 }));
}
