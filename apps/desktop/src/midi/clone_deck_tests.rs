// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/clone_deck_tests.rs — the tests of the instant double over MIDI.
//!
//! The instant double puts the track of a deck onto the other one.  The
//! controller may drive it: a button of the controller clones the deck it
//! belongs to.

use crate::dj::{DjMessage, DjState};
use crate::midi::binding::MidiBinding;
use crate::midi::controls::{MidiTarget, TargetGroup};
use crate::midi::dj_message_for;
use crate::midi::learn_tests::note_on;
use crate::midi::map::MidiMap;

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

#[test]
fn the_instant_double_of_a_deck_is_driven_by_a_key() {
    let target = MidiTarget::CloneDeck { deck: 0 };

    assert_eq!(target.label(), "Clone A");
    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::CloneDeckToOther(0))
    ));
    // The clone carries no value: the hardware cannot fight with the
    // software about it.
    assert!(!target.is_continuous());
    assert_eq!(target.deck(), Some(0));
    assert_eq!(target.group(), TargetGroup::DeckA);
}

#[test]
fn the_instant_double_of_the_second_deck_clones_that_deck() {
    let target = MidiTarget::CloneDeck { deck: 1 };

    assert_eq!(target.label(), "Clone B");
    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::CloneDeckToOther(1))
    ));
    assert_eq!(target.deck(), Some(1));
    assert_eq!(target.group(), TargetGroup::DeckB);
}

#[test]
fn the_instant_double_can_be_learned_from_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::CloneDeck { deck: 1 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(3, 33));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 3,
                note: 33
            }
        ))
    );
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::Note {
            channel: 3,
            note: 33
        })
    );
}
