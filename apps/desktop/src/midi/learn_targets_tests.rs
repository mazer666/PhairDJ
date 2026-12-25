// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/learn_targets_tests.rs — the tests of the MIDI learn for the
//! targets of the performance pads and of the effect rack.
//!
//! The tests cover the targets a DJ works with during a set: the hot
//! cue pads, the beat jumps, the loop, the slip mode, the slot of the
//! effect rack and the values of the effects.  They cover the groups
//! of the interface as well.
//!
//! The learn itself is covered in
//! [`learn_tests`](super::learn_tests).

use super::binding::MidiBinding;
use super::controls::{MidiControlMap, MidiTarget};
use super::learn_tests::{control_change, note_on};
use super::map::MidiMap;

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
    // The instant double of both decks is part of the list.
    assert!(all.contains(&MidiTarget::CloneDeck { deck: 0 }));
    assert!(all.contains(&MidiTarget::CloneDeck { deck: 1 }));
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
// The actions of the window
// ---------------------------------------------------------------------------

#[test]
fn the_actions_of_the_window_are_in_the_list() {
    let all = MidiTarget::all();

    assert!(all.contains(&MidiTarget::QuickLibraryExpandToggle));
    assert!(all.contains(&MidiTarget::ShortcutsToggle));
}

#[test]
fn the_actions_of_the_window_belong_to_the_group_of_the_window() {
    assert_eq!(
        MidiTarget::QuickLibraryExpandToggle.group().label(),
        "Window"
    );
    assert_eq!(MidiTarget::ShortcutsToggle.group().label(), "Window");
}

#[test]
fn the_quick_library_is_learned_from_a_key() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::QuickLibraryExpandToggle;

    map.arm_learn(target);
    let learned = map.learn_from_message(&note_on(3, 64));

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 3,
                note: 64
            }
        ))
    );
}

#[test]
fn the_shortcuts_reference_is_learned_from_a_continuous_control() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::ShortcutsToggle;

    map.arm_learn(target);
    let learned = map.learn_from_message(&control_change(5, 21, 64));

    assert_eq!(
        learned,
        Some((target, MidiBinding::ControlChange { channel: 5, cc: 21 }))
    );
}

#[test]
fn an_action_of_the_window_round_trips_through_the_profile() {
    let target = MidiTarget::QuickLibraryExpandToggle;
    let binding = MidiBinding::Note {
        channel: 2,
        note: 70,
    };

    let text = serde_json::to_string(&target).expect("the target is written");
    assert!(text.contains("quick_library_expand_toggle"), "{text}");

    let read: MidiTarget = serde_json::from_str(&text).expect("the target is read");
    assert_eq!(read, target);

    let map = MidiControlMap::from_assignments([(target, binding)]);
    assert_eq!(map.binding_for(target), Some(binding));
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
    assert!(all.contains(&MidiTarget::CueSplitToggle));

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
    // The instant double of both decks is part of the list as well:
    // the controller can clone a deck onto the other one.
    //
    // The values of the effect rack are part of the list as well: the
    // slot that is in front of the deck, the rate, the depth and the
    // feedback of the flanger and of the phaser, the feedback of the
    // echo and the decay of the reverb — nine targets for every deck.
    // The split of the cue bus belongs to the list as well.
    // The two actions of the window belong to the list as well: the
    // quick library and the reference of the keyboard shortcuts.
    assert_eq!(all.len(), 105);
}
