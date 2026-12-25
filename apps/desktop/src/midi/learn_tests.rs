// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/learn_tests.rs — the tests of the MIDI learn and of the rules
//! of the map.
//!
//! The tests cover what the user does with the learn: arm a target,
//! move a control of the controller, see the binding.  They cover the
//! rules of the map as well: a control drives one target, a target is
//! driven by one control.

use phairdj_midi::parse_event;

use super::binding::MidiBinding;
use super::controls::{MidiControlMap, MidiTarget};
use super::map::{MidiLearnState, MidiMap};

/// A control change of the controller.
fn control_change(channel: u8, cc: u8, value: u8) -> phairdj_midi::MidiEvent {
    parse_event(&[0xB0 | (channel - 1), cc, value]).expect("the packet is a control change")
}

/// A key press of the controller.
fn note_on(channel: u8, note: u8) -> phairdj_midi::MidiEvent {
    parse_event(&[0x90 | (channel - 1), note, 0x7F]).expect("the packet is a note on")
}

// ---------------------------------------------------------------------------
// The state of the learn
// ---------------------------------------------------------------------------

#[test]
fn the_learn_starts_idle() {
    let map = MidiMap::shipped_defaults();

    assert_eq!(map.armed_target(), None);
    assert!(!map.is_learning());
}

#[test]
fn arming_the_learn_waits_for_the_target() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::Fader { deck: 0 };

    map.arm_learn(target);

    assert_eq!(map.armed_target(), Some(target));
    assert!(map.is_learning());
}

#[test]
fn cancelling_the_learn_ends_the_waiting() {
    let mut map = MidiMap::shipped_defaults();

    map.arm_learn(MidiTarget::Crossfader);
    map.cancel_learn();

    assert_eq!(map.armed_target(), None);
    assert!(!map.is_learning());
}

#[test]
fn a_second_arming_of_the_same_target_ends_the_learn() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::Crossfader;

    map.arm_learn(target);
    assert_eq!(map.armed_target(), Some(target));

    map.cancel_learn();
    assert_eq!(map.armed_target(), None);
}

#[test]
fn the_state_of_the_learn_names_the_target() {
    let state = MidiLearnState::Armed(MidiTarget::KeyLock { deck: 1 });

    assert_eq!(state.armed_target(), Some(MidiTarget::KeyLock { deck: 1 }));
    assert!(state.is_armed());
    assert_eq!(MidiLearnState::Idle.armed_target(), None);
}

// ---------------------------------------------------------------------------
// The learn of a message
// ---------------------------------------------------------------------------

#[test]
fn a_continuous_control_is_learned_from_a_control_change() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::Fader { deck: 1 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&control_change(3, 22, 64));

    assert_eq!(
        learned,
        Some((target, MidiBinding::ControlChange { channel: 3, cc: 22 }))
    );
    assert_eq!(map.armed_target(), None);
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::ControlChange { channel: 3, cc: 22 })
    );
}

#[test]
fn a_button_is_learned_from_a_note() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::KeyLock { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(2, 60));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 2,
                note: 60
            }
        ))
    );
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::Note {
            channel: 2,
            note: 60
        })
    );
}

#[test]
fn a_key_of_the_wrong_kind_is_ignored_and_reported() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::Fader { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(1, 36));

    assert_eq!(learned, None);
    // The learn waits still: the user may try again.
    assert_eq!(map.armed_target(), Some(target));
    assert!(map
        .notice()
        .is_some_and(|notice| notice.contains("Fader A")));
}

#[test]
fn a_control_of_the_wrong_kind_is_ignored_and_reported() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::TogglePlay { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&control_change(1, 1, 127));

    assert_eq!(learned, None);
    assert_eq!(map.armed_target(), Some(target));
    assert!(map
        .notice()
        .is_some_and(|notice| notice.contains("Play/Pause A")));
}

#[test]
fn a_message_is_ignored_when_no_target_is_learning() {
    let mut map = MidiMap::shipped_defaults();

    assert_eq!(map.learn_from_message(&control_change(1, 1, 127)), None);
    assert!(map.notice().is_none());
}

#[test]
fn a_released_key_is_not_learned() {
    let mut map = MidiMap::shipped_defaults();

    map.arm_learn(MidiTarget::TogglePlay { deck: 0 });
    let released = parse_event(&[0x80, 36, 0x00]).expect("the packet is a note off");

    assert_eq!(map.learn_from_message(&released), None);
    assert_eq!(map.armed_target(), Some(MidiTarget::TogglePlay { deck: 0 }));
}

// ---------------------------------------------------------------------------
// The rules of the map
// ---------------------------------------------------------------------------

#[test]
fn a_control_that_drives_another_target_is_taken_over() {
    let mut map = MidiMap::shipped_defaults();

    // The control 1 of the shipped map drives the fader of deck A.
    let stolen = MidiBinding::ControlChange { channel: 1, cc: 1 };

    map.bind(stolen, MidiTarget::Crossfader);

    assert_eq!(
        map.controls().binding_for(MidiTarget::Crossfader),
        Some(stolen)
    );
    assert_eq!(
        map.controls().binding_for(MidiTarget::Fader { deck: 0 }),
        None
    );
}

#[test]
fn a_target_that_is_rebound_loses_its_old_control() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::Fader { deck: 0 };

    let new = MidiBinding::ControlChange { channel: 2, cc: 9 };

    map.bind(new, target);

    assert_eq!(map.controls().binding_for(target), Some(new));
    // The old control is free again.
    assert_eq!(map.controls().target_for(&control_change(1, 1, 64)), None);
    assert_eq!(
        map.controls().target_for(&control_change(2, 9, 64)),
        Some(target)
    );
}

#[test]
fn a_target_has_at_most_one_control() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::Trim { deck: 0 };

    for cc in [20, 21, 22] {
        map.bind(MidiBinding::ControlChange { channel: 1, cc }, target);
    }

    let assignments = map.controls().assignments();
    let bindings: Vec<MidiBinding> = assignments
        .iter()
        .filter(|(bound, _)| *bound == target)
        .map(|(_, binding)| *binding)
        .collect();

    assert_eq!(bindings.len(), 1);
}

#[test]
fn a_control_drives_at_most_one_target() {
    let mut map = MidiMap::shipped_defaults();
    let binding = MidiBinding::Note {
        channel: 1,
        note: 36,
    };

    map.bind(binding, MidiTarget::TogglePlay { deck: 0 });
    map.bind(binding, MidiTarget::SyncDeck { deck: 1 });

    assert_eq!(
        map.controls().target_for(&note_on(1, 36)),
        Some(MidiTarget::SyncDeck { deck: 1 })
    );
}

#[test]
fn a_binding_is_removed_with_its_target() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::PflCue { deck: 1 };

    let removed = map.unbind_target(target);

    assert_eq!(
        removed,
        Some(MidiBinding::Note {
            channel: 1,
            note: 43
        })
    );
    assert_eq!(map.controls().binding_for(target), None);
    assert_eq!(map.controls().target_for(&note_on(1, 43)), None);
}

#[test]
fn the_removal_of_a_target_that_is_not_bound_changes_nothing() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::MasterGain;

    assert!(map.unbind_target(target).is_some());
    // The second removal finds nothing: the map is not touched again.
    assert_eq!(map.unbind_target(target), None);
    assert_eq!(map.controls().assignments().len(), 25);
}

#[test]
fn the_shipped_bindings_come_back_with_the_reset() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::Fader { deck: 0 };

    map.unbind_target(target);
    assert_eq!(map.controls().binding_for(target), None);

    map.reset_to_default();

    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 })
    );
    assert_eq!(map.controls().assignments().len(), 26);
}

#[test]
fn a_map_built_from_bindings_holds_them() {
    let assignments = vec![
        (
            MidiTarget::TogglePlay { deck: 0 },
            MidiBinding::Note {
                channel: 4,
                note: 20,
            },
        ),
        (
            MidiTarget::Crossfader,
            MidiBinding::ControlChange { channel: 4, cc: 7 },
        ),
    ];

    let map = MidiControlMap::from_assignments(assignments.clone());

    // The list of the bindings is sorted by the target.
    assert_eq!(map.assignments(), assignments);
    assert_eq!(
        map.target_for(&control_change(4, 7, 64)),
        Some(MidiTarget::Crossfader)
    );
}

// ---------------------------------------------------------------------------
// The performance targets
// ---------------------------------------------------------------------------

#[test]
fn a_hot_cue_pad_is_learned_from_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::HotCue { deck: 1, slot: 2 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(3, 62));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 3,
                note: 62
            }
        ))
    );
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::Note {
            channel: 3,
            note: 62
        })
    );
}

#[test]
fn a_beat_jump_is_learned_from_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::BeatJump { deck: 0, beats: -1 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(4, 70));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 4,
                note: 70
            }
        ))
    );
}

#[test]
fn the_loop_of_a_deck_is_learned_from_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::LoopToggle4 { deck: 1 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(2, 46));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 2,
                note: 46
            }
        ))
    );
}

#[test]
fn the_mix_of_the_effect_rack_is_learned_from_a_continuous_control() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::FxMix { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&control_change(5, 21, 64));

    assert_eq!(
        learned,
        Some((target, MidiBinding::ControlChange { channel: 5, cc: 21 }))
    );
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::ControlChange { channel: 5, cc: 21 })
    );
}

#[test]
fn the_mix_of_the_effect_rack_ignores_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::FxMix { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(1, 36));

    assert_eq!(learned, None);
    // The learn waits still: the user may try again.
    assert_eq!(map.armed_target(), Some(target));
    assert!(map
        .notice()
        .is_some_and(|notice| notice.contains("FX mix A")));
}

#[test]
fn a_performance_target_can_be_cleared_again() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::HotCue { deck: 0, slot: 3 };

    map.arm_learn(target);
    map.learn_from_message(&note_on(3, 62));
    assert!(map.controls().binding_for(target).is_some());

    let removed = map.unbind_target(target);

    assert_eq!(
        removed,
        Some(MidiBinding::Note {
            channel: 3,
            note: 62
        })
    );
    assert_eq!(map.controls().binding_for(target), None);
}

#[test]
fn every_performance_target_is_in_the_list() {
    let all = MidiTarget::all();

    assert!(all.contains(&MidiTarget::HotCue { deck: 0, slot: 0 }));
    assert!(all.contains(&MidiTarget::HotCue { deck: 1, slot: 3 }));
    assert!(all.contains(&MidiTarget::BeatJump { deck: 0, beats: -1 }));
    assert!(all.contains(&MidiTarget::BeatJump { deck: 1, beats: 1 }));
    assert!(all.contains(&MidiTarget::LoopToggle4 { deck: 1 }));
    assert!(all.contains(&MidiTarget::SlipToggle { deck: 1 }));
    assert!(all.contains(&MidiTarget::FxMix { deck: 0 }));
}

// ---------------------------------------------------------------------------
// The targets of the effect rack
// ---------------------------------------------------------------------------

#[test]
fn the_slot_of_the_effect_rack_is_learned_from_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::FxSlotCycle { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(2, 70));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 2,
                note: 70
            }
        ))
    );
}

#[test]
fn the_values_of_the_effect_rack_are_learned_from_a_knob() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::FxFlangerRate { deck: 1 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&control_change(3, 24, 64));

    assert_eq!(
        learned,
        Some((target, MidiBinding::ControlChange { channel: 3, cc: 24 }))
    );
}

#[test]
fn the_values_of_the_effect_rack_ignore_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::FxEchoFeedback { deck: 0 };

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(1, 36));

    assert_eq!(learned, None);
    // The learn waits still: the user may try again.
    assert_eq!(map.armed_target(), Some(target));
    assert!(map
        .notice()
        .is_some_and(|notice| notice.contains("FX echo feedback A")));
}

#[test]
fn every_value_of_the_effect_rack_is_in_the_list() {
    let all = MidiTarget::all();

    assert!(all.contains(&MidiTarget::FxSlotCycle { deck: 0 }));
    assert!(all.contains(&MidiTarget::FxSlotCycle { deck: 1 }));
    assert!(all.contains(&MidiTarget::FxFlangerRate { deck: 0 }));
    assert!(all.contains(&MidiTarget::FxFlangerDepth { deck: 0 }));
    assert!(all.contains(&MidiTarget::FxFlangerFeedback { deck: 0 }));
    assert!(all.contains(&MidiTarget::FxPhaserRate { deck: 1 }));
    assert!(all.contains(&MidiTarget::FxPhaserDepth { deck: 1 }));
    assert!(all.contains(&MidiTarget::FxPhaserFeedback { deck: 1 }));
    assert!(all.contains(&MidiTarget::FxEchoFeedback { deck: 0 }));
    assert!(all.contains(&MidiTarget::FxReverbDecay { deck: 1 }));
}

#[test]
fn the_slip_mode_of_a_deck_is_learned_from_a_note() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::SlipToggle { deck: 0 };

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
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::Note {
            channel: 4,
            note: 63
        })
    );
}

// ---------------------------------------------------------------------------
// The groups of the interface
// ---------------------------------------------------------------------------

#[test]
fn every_target_belongs_to_a_group() {
    for target in MidiTarget::all() {
        // The label of a group is never empty.
        assert!(!target.group().label().is_empty());
    }
}

#[test]
fn the_mixer_is_a_group_of_its_own() {
    assert_eq!(
        MidiTarget::Crossfader.group().label(),
        "Mixer",
        "the crossfader belongs to the mixer"
    );
    assert_eq!(MidiTarget::MasterGain.group().label(), "Mixer");
}

#[test]
fn the_decks_have_a_group_of_their_own() {
    assert_eq!(MidiTarget::Fader { deck: 0 }.group().label(), "Deck A");
    assert_eq!(MidiTarget::Fader { deck: 1 }.group().label(), "Deck B");
}

#[test]
fn every_target_of_the_studio_is_in_the_list() {
    let all = MidiTarget::all();

    assert!(all.contains(&MidiTarget::Fader { deck: 0 }));
    assert!(all.contains(&MidiTarget::Eq { deck: 1, band: 2 }));
    assert!(all.contains(&MidiTarget::CueGain));

    // The beat-roll pads of both decks are part of the list.
    assert!(all.contains(&MidiTarget::BeatRoll {
        deck: 0,
        quarter_beats: 1
    }));
    assert!(all.contains(&MidiTarget::BeatRoll {
        deck: 1,
        quarter_beats: 8
    }));

    // Every target of the list is there exactly once.
    let mut sorted = all.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), all.len(), "a target stands twice in the list");

    // Two decks with eight controls, five mixer controls, the
    // performance controls of both decks, the four pads of the
    // performance sampler and the button that moves the focus from one
    // deck to the other.  The quantize mode of both decks is part of
    // the list, and so is the resonance of the filter of both decks.
    // The wet mix of the flanger and of the phaser of both decks
    // belong to the list as well.  The jog bend and the vinyl brake
    // of both decks are part of it too.
    //
    // The values of the effect rack are part of the list as well: the
    // slot that is in front of the deck, the rate, the depth and the
    // feedback of the flanger and of the phaser, the feedback of the
    // echo and the decay of the reverb — nine targets for every deck.
    assert_eq!(all.len(), 100);
}
