// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/profile_tests.rs — the tests of the controller profiles.
//!
//! The tests cover the file of the user: the round trip of a profile,
//! the fallback of a damaged file and the permissions of the file.  They
//! cover the built-in presets as well: the user picks one and the
//! bindings of the controller change with it.

use super::binding::MidiBinding;
use super::controls::MidiTarget;
use super::map::MidiMap;
use super::profile::{ControllerPreset, MidiProfile, PROFILE_FILE_NAME};

/// The directory of a profile in a temporary directory.
fn profile_path(directory: &std::path::Path) -> std::path::PathBuf {
    directory.join(PROFILE_FILE_NAME)
}

// ---------------------------------------------------------------------------
// The round trip of a profile
// ---------------------------------------------------------------------------

#[test]
fn a_profile_survives_the_round_trip_through_the_file() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    let mut map = MidiMap::shipped_defaults();
    map.bind(
        MidiBinding::ControlChange { channel: 5, cc: 30 },
        MidiTarget::Crossfader,
    );
    map.unbind_target(MidiTarget::CueGain);

    let profile = MidiProfile::from_map(
        "My Controller",
        ControllerPreset::PhairDJDefault,
        map.controls(),
    );
    profile.save(&path).expect("the profile is written");

    let read = MidiProfile::load(&path)
        .expect("the profile is read")
        .expect("the profile is there");

    assert_eq!(read.name, "My Controller");
    assert_eq!(read.preset(), Some(ControllerPreset::PhairDJDefault));
    assert_eq!(read.to_map().assignments(), map.controls().assignments());
}

#[test]
fn a_profile_that_was_never_written_is_not_an_error() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    assert_eq!(MidiProfile::load(&path).expect("the profile is read"), None);
}

#[test]
fn a_damaged_profile_is_reported_and_never_guessed() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    std::fs::write(&path, "{ this is not a profile").expect("the file is written");

    let outcome = MidiProfile::load(&path);

    assert!(outcome.is_err(), "a damaged profile must be reported");
    let error = outcome.expect_err("the profile is damaged").to_lowercase();
    assert!(
        error.contains("damaged"),
        "the report names the damage: {error}"
    );
}

#[test]
fn a_profile_of_an_unknown_version_is_refused() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    std::fs::write(
        &path,
        r#"{"version": 99, "name": "x", "preset": "phairdj_default", "assignments": []}"#,
    )
    .expect("the file is written");

    let outcome = MidiProfile::load(&path);

    assert!(outcome.is_err(), "an unknown version must be refused");
    assert!(outcome
        .expect_err("the version is unknown")
        .contains("version"));
}

#[test]
fn the_file_of_the_profile_is_readable_by_the_owner_only() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    let profile = MidiProfile::from_map(
        "My Controller",
        ControllerPreset::PhairDJDefault,
        MidiMap::shipped_defaults().controls(),
    );
    profile.save(&path).expect("the profile is written");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mode = std::fs::metadata(&path)
            .expect("the file is there")
            .permissions()
            .mode();

        assert_eq!(mode & 0o777, 0o600, "the profile belongs to the user alone");
    }
}

#[test]
fn a_profile_never_leaves_a_temporary_file_behind() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    let profile = MidiProfile::from_map(
        "My Controller",
        ControllerPreset::PhairDJDefault,
        MidiMap::shipped_defaults().controls(),
    );
    profile.save(&path).expect("the profile is written");

    let leftovers: Vec<String> = std::fs::read_dir(directory.path())
        .expect("the directory is read")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();

    assert!(
        leftovers.is_empty(),
        "no temporary file is left: {leftovers:?}"
    );
}

// ---------------------------------------------------------------------------
// The built-in presets
// ---------------------------------------------------------------------------

#[test]
fn the_application_ships_at_least_three_presets() {
    assert!(ControllerPreset::all().len() >= 3);
}

#[test]
fn the_presets_have_a_name_and_an_identifier() {
    for preset in ControllerPreset::all() {
        assert!(!preset.label().is_empty());
        assert_eq!(ControllerPreset::from_id(preset.id()), Some(preset));
    }
}

#[test]
fn the_two_presets_bind_their_controls_differently() {
    let default = ControllerPreset::PhairDJDefault.bindings();
    let two_deck = ControllerPreset::TwoDeckStandard.bindings();

    assert_eq!(
        default.binding_for(MidiTarget::Fader { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 })
    );
    assert_eq!(
        two_deck.binding_for(MidiTarget::Fader { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 })
    );

    // The second preset knows fewer controls: the equaliser and the
    // trims of the shipped map are not part of it.
    assert_eq!(default.assignments().len(), 26);
    assert_eq!(two_deck.assignments().len(), 16);
    assert_eq!(
        two_deck.binding_for(MidiTarget::Eq { deck: 0, band: 0 }),
        None
    );
}

#[test]
fn a_preset_binds_every_control_it_names() {
    let two_deck = ControllerPreset::TwoDeckStandard.bindings();

    assert_eq!(
        two_deck.binding_for(MidiTarget::TogglePlay { deck: 1 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 37
        })
    );
    assert_eq!(
        two_deck.binding_for(MidiTarget::CueMix),
        Some(MidiBinding::ControlChange { channel: 1, cc: 7 })
    );
}

// ---------------------------------------------------------------------------
// The preset in the style of a DDJ-FLX4
// ---------------------------------------------------------------------------

#[test]
fn the_third_preset_sends_the_second_deck_on_the_second_channel() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    assert_eq!(
        flx4.binding_for(MidiTarget::TogglePlay { deck: 0 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 36
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::TogglePlay { deck: 1 }),
        Some(MidiBinding::Note {
            channel: 2,
            note: 36
        })
    );

    // The controls of the two decks stand on their own channel.
    assert_eq!(
        flx4.binding_for(MidiTarget::Fader { deck: 1 }),
        Some(MidiBinding::ControlChange { channel: 2, cc: 1 })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::Fader { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 })
    );
}

#[test]
fn the_third_preset_binds_the_performance_controls() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    assert_eq!(
        flx4.binding_for(MidiTarget::HotCue { deck: 0, slot: 0 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 40
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::HotCue { deck: 1, slot: 3 }),
        Some(MidiBinding::Note {
            channel: 2,
            note: 43
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::BeatJump { deck: 1, beats: -1 }),
        Some(MidiBinding::Note {
            channel: 2,
            note: 45
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::LoopToggle4 { deck: 0 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 46
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::FxMix { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 7 })
    );
}

#[test]
fn the_third_preset_binds_the_slip_mode_and_the_beat_roll_pads() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    assert_eq!(
        flx4.binding_for(MidiTarget::SlipToggle { deck: 0 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 48
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::SlipToggle { deck: 1 }),
        Some(MidiBinding::Note {
            channel: 2,
            note: 48
        })
    );

    for (index, quarter_beats) in [1u8, 2, 4, 8].iter().enumerate() {
        let note = 49 + index as u8;

        assert_eq!(
            flx4.binding_for(MidiTarget::BeatRoll {
                deck: 0,
                quarter_beats: *quarter_beats,
            }),
            Some(MidiBinding::Note { channel: 1, note })
        );
        assert_eq!(
            flx4.binding_for(MidiTarget::BeatRoll {
                deck: 1,
                quarter_beats: *quarter_beats,
            }),
            Some(MidiBinding::Note { channel: 2, note })
        );
    }
}

#[test]
fn the_third_preset_binds_the_pads_of_the_second_bank_of_the_hot_cues() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    // The pads five to eight follow the beat-roll pads: they take the
    // notes 53 to 56 on the channel of their deck.
    for (offset, slot) in [4usize, 5, 6, 7].iter().enumerate() {
        let note = 53 + offset as u8;

        assert_eq!(
            flx4.binding_for(MidiTarget::HotCue {
                deck: 0,
                slot: *slot,
            }),
            Some(MidiBinding::Note { channel: 1, note })
        );
        assert_eq!(
            flx4.binding_for(MidiTarget::HotCue {
                deck: 1,
                slot: *slot,
            }),
            Some(MidiBinding::Note { channel: 2, note })
        );
    }
}

#[test]
fn the_pads_of_the_second_bank_of_the_hot_cues_hold_no_other_control() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();
    let assignments = flx4.assignments();

    // The notes of the second bank drive the eight hot cue pads and
    // nothing else: no other target of the preset shares one of them.
    let second_bank: Vec<u8> = (53..=56).collect();

    for (target, binding) in &assignments {
        let MidiBinding::Note { channel, note } = binding else {
            continue;
        };

        if second_bank.contains(note) {
            let MidiTarget::HotCue { slot, .. } = target else {
                panic!("the note {note} on the channel {channel} drives {target:?}");
            };

            assert!(
                (4..=7).contains(slot),
                "the note {note} drives the pad {slot} of the second bank"
            );
        }
    }

    // Every note of the second bank is bound once on every deck.
    assert_eq!(
        assignments
            .iter()
            .filter(|(_, binding)| matches!(
                binding,
                MidiBinding::Note { note, .. } if (53..=56).contains(note)
            ))
            .count(),
        8,
        "four pads on two decks"
    );
}

#[test]
fn the_third_preset_binds_the_jog_bend_and_the_vinyl_brake() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    // The jog bend is a knob of the platter: it follows the controls of
    // the mixer of the deck.
    assert_eq!(
        flx4.binding_for(MidiTarget::JogBend { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 10 })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::JogBend { deck: 1 }),
        Some(MidiBinding::ControlChange { channel: 2, cc: 10 })
    );

    // The vinyl brake is a button of the platter: it follows the
    // second bank of the hot cue pads.
    assert_eq!(
        flx4.binding_for(MidiTarget::VinylBrake { deck: 0 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 57
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::VinylBrake { deck: 1 }),
        Some(MidiBinding::Note {
            channel: 2,
            note: 57
        })
    );
}

#[test]
fn the_third_preset_binds_the_slot_and_the_values_of_the_effect_rack() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    // The slot that is in front of the deck is a button.
    assert_eq!(
        flx4.binding_for(MidiTarget::FxSlotCycle { deck: 0 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 58
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::FxSlotCycle { deck: 1 }),
        Some(MidiBinding::Note {
            channel: 2,
            note: 58
        })
    );

    // The values of the rack follow the jog bend on the controls 11 to
    // 21 of the channel of the deck.
    for (offset, target) in [
        MidiTarget::FxFlangerWet { deck: 0 },
        MidiTarget::FxPhaserWet { deck: 0 },
        MidiTarget::FxFlangerRate { deck: 0 },
        MidiTarget::FxFlangerDepth { deck: 0 },
        MidiTarget::FxFlangerFeedback { deck: 0 },
        MidiTarget::FxPhaserRate { deck: 0 },
        MidiTarget::FxPhaserDepth { deck: 0 },
        MidiTarget::FxPhaserFeedback { deck: 0 },
        MidiTarget::FxEchoFeedback { deck: 0 },
        MidiTarget::FxReverbDecay { deck: 0 },
    ]
    .into_iter()
    .enumerate()
    {
        let cc = 11 + offset as u8;

        assert_eq!(
            flx4.binding_for(target),
            Some(MidiBinding::ControlChange { channel: 1, cc })
        );
    }
}

#[test]
fn the_new_bindings_of_the_third_preset_take_no_control_away() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    // The mixer of the studio keeps its two controls.
    assert_eq!(
        flx4.binding_for(MidiTarget::Crossfader),
        Some(MidiBinding::ControlChange { channel: 1, cc: 8 })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::CueMix),
        Some(MidiBinding::ControlChange { channel: 1, cc: 9 })
    );

    // The mixer of the decks keeps its controls.
    assert_eq!(
        flx4.binding_for(MidiTarget::Fader { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::Eq { deck: 0, band: 2 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 6 })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::FxMix { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 7 })
    );

    // The transport and the pads keep their keys.
    assert_eq!(
        flx4.binding_for(MidiTarget::TogglePlay { deck: 0 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 36
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::HotCue { deck: 0, slot: 7 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 56
        })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::BeatRoll {
            deck: 0,
            quarter_beats: 8,
        }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 52
        })
    );
}

#[test]
fn no_two_bindings_of_the_third_preset_share_a_control() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();
    let assignments = flx4.assignments();

    // A control of the controller drives one target; a target is driven
    // by one control.  The map keeps that rule, so a binding that would
    // break it is never stored.
    assert_eq!(
        assignments.len(),
        assignments
            .iter()
            .map(|(target, _)| *target)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        "two targets share one control"
    );

    assert_eq!(
        assignments.len(),
        assignments
            .iter()
            .map(|(_, binding)| *binding)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        "one control drives two targets"
    );
}

#[test]
fn the_third_preset_binds_the_mixer_of_the_studio() {
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    assert_eq!(
        flx4.binding_for(MidiTarget::Crossfader),
        Some(MidiBinding::ControlChange { channel: 1, cc: 8 })
    );
    assert_eq!(
        flx4.binding_for(MidiTarget::CueMix),
        Some(MidiBinding::ControlChange { channel: 1, cc: 9 })
    );
}

#[test]
fn the_third_preset_differs_from_the_other_two() {
    let default = ControllerPreset::PhairDJDefault.bindings();
    let two_deck = ControllerPreset::TwoDeckStandard.bindings();
    let flx4 = ControllerPreset::DdjFlx4Style.bindings();

    // Twenty-three keys and eighteen continuous controls per deck, plus
    // the crossfader and the cue mix of the mixer.
    assert_eq!(flx4.assignments().len(), 84);
    assert_ne!(flx4.assignments(), default.assignments());
    assert_ne!(flx4.assignments(), two_deck.assignments());

    // The shipped bindings do not know the performance controls.
    assert_eq!(
        default.binding_for(MidiTarget::HotCue { deck: 0, slot: 0 }),
        None
    );
    assert_eq!(two_deck.binding_for(MidiTarget::FxMix { deck: 0 }), None);
}
