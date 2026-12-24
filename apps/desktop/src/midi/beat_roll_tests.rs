// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/beat_roll_tests.rs — the tests of the beat-roll pads of a
//! controller.
//!
//! The beat-roll of a deck has four pads: a quarter beat, a half beat, a
//! beat and two beats.  A pad of a controller is a key press; the press
//! runs the beat-roll of the deck, the same press again ends it.

use phairdj_midi::parse_event;

use crate::dj::{DjMessage, DjState};

use super::binding::MidiBinding;
use super::controls::{beat_roll_beats, MidiTarget, BEAT_ROLL_QUARTER_BEATS};
use super::dj_message_for;
use super::map::MidiMap;

/// A key press of the controller.
fn note_on(channel: u8, note: u8) -> phairdj_midi::MidiEvent {
    parse_event(&[0x90 | (channel - 1), note, 0x7F]).expect("the packet is a note on")
}

/// The key that a pad of the learn is bound to.
fn learned_binding(target: MidiTarget) -> MidiBinding {
    let mut map = MidiMap::shipped_defaults();
    map.arm_learn(target);

    let event = note_on(6, 70);
    let learned = map
        .learn_from_message(&event)
        .expect("the learn finds the key");

    assert_eq!(learned.0, target);

    learned.1
}

#[test]
fn the_four_pads_of_the_beat_roll_are_quarter_beats() {
    assert_eq!(BEAT_ROLL_QUARTER_BEATS, [1, 2, 4, 8]);
}

#[test]
fn the_size_of_a_pad_is_counted_in_beats() {
    assert_eq!(beat_roll_beats(1), Some(0.25));
    assert_eq!(beat_roll_beats(2), Some(0.5));
    assert_eq!(beat_roll_beats(4), Some(1.0));
    assert_eq!(beat_roll_beats(8), Some(2.0));
}

#[test]
fn a_size_the_studio_does_not_know_drives_nothing() {
    assert_eq!(beat_roll_beats(3), None);
    assert_eq!(beat_roll_beats(0), None);
}

#[test]
fn every_pad_of_the_beat_roll_can_be_learned() {
    for quarter_beats in BEAT_ROLL_QUARTER_BEATS {
        for deck in 0..2 {
            let target = MidiTarget::BeatRoll {
                deck,
                quarter_beats,
            };
            let binding = learned_binding(target);

            assert_eq!(
                binding,
                MidiBinding::Note {
                    channel: 6,
                    note: 70
                },
                "the pad of {quarter_beats} quarter beats is learned"
            );
        }
    }
}

#[test]
fn a_learned_pad_runs_the_beat_roll_of_its_deck() {
    for quarter_beats in BEAT_ROLL_QUARTER_BEATS {
        for deck in 0..2u32 {
            let target = MidiTarget::BeatRoll {
                deck: deck as usize,
                quarter_beats,
            };

            let message = dj_message_for(&DjState::without_engine(), &target, 0.0)
                .expect("the pad drives the studio");

            match message {
                DjMessage::ToggleBeatRoll { deck: got, beats } => {
                    assert_eq!(got, deck, "the pad drives its own deck");
                    assert_eq!(
                        beats,
                        beat_roll_beats(quarter_beats).expect("the size is known"),
                        "the pad of {quarter_beats} quarter beats runs the roll"
                    );
                }
                other => panic!("the pad must run a beat-roll, got {other:?}"),
            }
        }
    }
}

#[test]
fn a_pad_of_a_learned_key_drives_the_beat_roll() {
    let target = MidiTarget::BeatRoll {
        deck: 0,
        quarter_beats: 4,
    };

    let mut map = MidiMap::shipped_defaults();
    map.bind(
        MidiBinding::Note {
            channel: 3,
            note: 22,
        },
        target,
    );

    let event = note_on(3, 22);

    assert_eq!(map.controls().target_for(&event), Some(target));
}

#[test]
fn the_release_of_a_pad_drives_nothing() {
    let target = MidiTarget::BeatRoll {
        deck: 0,
        quarter_beats: 8,
    };

    let mut map = MidiMap::shipped_defaults();
    map.bind(
        MidiBinding::Note {
            channel: 3,
            note: 22,
        },
        target,
    );

    let release = parse_event(&[0x80 | 2, 22, 0x00]).expect("the packet is a note off");

    assert_eq!(map.controls().target_for(&release), None);
}

#[test]
fn a_pad_of_the_beat_roll_is_a_trigger_and_not_a_fader() {
    let target = MidiTarget::BeatRoll {
        deck: 0,
        quarter_beats: 1,
    };

    assert!(!target.is_continuous());
    assert_eq!(target.deck(), Some(0));
    assert_eq!(target.expected_binding(), super::binding::BindingKind::Note);
}

#[test]
fn the_pads_of_the_beat_roll_are_named_after_their_size() {
    assert_eq!(
        MidiTarget::BeatRoll {
            deck: 0,
            quarter_beats: 1
        }
        .label(),
        "Beat roll 1/4B A"
    );
    assert_eq!(
        MidiTarget::BeatRoll {
            deck: 1,
            quarter_beats: 8
        }
        .label(),
        "Beat roll 2B B"
    );
}
