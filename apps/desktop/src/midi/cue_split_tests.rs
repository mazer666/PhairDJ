// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/cue_split_tests.rs — the tests of the MIDI target of the split cue.
//!
//! The split of the cue bus is a switch of the mixer: a button of the
//! controller engages it and releases it again.  The tests cover the
//! three things the target has to get right:
//!
//!   * the target drives the message of the studio that toggles the
//!     switch,
//!   * the target is a button and not a knob, so it is learned from a
//!     note and needs no soft takeover,
//!   * the target sits in the group of the mixer.

use crate::dj::{DjMessage, DjState};
use crate::midi::binding::MidiBinding;
use crate::midi::controls::{MidiTarget, TargetGroup};
use crate::midi::map::MidiMap;
use crate::midi::{dj_message_for, takeover_targets_for};

use super::learn_tests::note_on;

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

#[test]
fn a_button_of_the_controller_toggles_the_split_of_the_cue_bus() {
    let target = MidiTarget::CueSplitToggle;

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::ToggleCueSplit)
    ));
}

#[test]
fn the_split_of_the_cue_bus_is_a_button_of_the_mixer() {
    let target = MidiTarget::CueSplitToggle;

    assert!(!target.is_continuous(), "the switch carries no value");
    assert_eq!(target.deck(), None, "the switch belongs to no deck");
    assert_eq!(target.group(), TargetGroup::Mixer);
}

#[test]
fn the_split_of_the_cue_bus_is_learned_from_a_note() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::CueSplitToggle;

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(2, 63));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 2,
                note: 63
            }
        ))
    );
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::Note {
            channel: 2,
            note: 63
        })
    );
}

#[test]
fn the_split_of_the_cue_bus_needs_no_soft_takeover() {
    // The switch has no value to hand over: the hardware and the
    // software cannot fight over it.
    assert!(takeover_targets_for(&DjMessage::ToggleCueSplit).is_empty());
}
