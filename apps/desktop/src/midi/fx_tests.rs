// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/fx_tests.rs — the tests of the MIDI targets of the wet mixes
//! of the flanger and of the phaser.
//!
//! Both targets are continuous controls: a knob of the controller moves
//! the wet mix of the effect, so they need the soft takeover (MIDI-007).
//! The tests cover the three things the targets have to get right:
//!
//!   * the target drives the message of the studio that moves the wet
//!     mix,
//!   * the range of the target is the range of the wet mix,
//!   * the takeover of the target is armed when the software moves the
//!     wet mix.

use crate::dj::{DjMessage, DjState, FxParameter};
use crate::midi::controls::MidiTarget;
use crate::midi::{dj_message_for, takeover_targets_for};

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

#[test]
fn a_knob_of_the_controller_drives_the_wet_mix_of_the_flanger() {
    let target = MidiTarget::FxFlangerWet { deck: 1 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.5),
        Some(DjMessage::SetFxParameter {
            deck: 1,
            parameter: FxParameter::FlangerWet,
            value: 0.5
        })
    ));
}

#[test]
fn a_knob_of_the_controller_drives_the_wet_mix_of_the_phaser() {
    let target = MidiTarget::FxPhaserWet { deck: 0 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.25),
        Some(DjMessage::SetFxParameter {
            deck: 0,
            parameter: FxParameter::PhaserWet,
            value: 0.25
        })
    ));
}

#[test]
fn the_wet_mixes_are_continuous_controls() {
    assert!(MidiTarget::FxFlangerWet { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxPhaserWet { deck: 1 }.is_continuous());
    assert_eq!(MidiTarget::FxFlangerWet { deck: 0 }.deck(), Some(0));
    assert_eq!(MidiTarget::FxPhaserWet { deck: 1 }.deck(), Some(1));
}

#[test]
fn the_range_of_the_targets_is_the_range_of_the_wet_mix() {
    assert_eq!(
        MidiTarget::FxFlangerWet { deck: 0 }.software_range(),
        (0.0, 1.0)
    );
    assert_eq!(
        MidiTarget::FxPhaserWet { deck: 0 }.software_range(),
        (0.0, 1.0)
    );
}

#[test]
fn the_takeover_is_armed_when_the_software_moves_the_wet_mix() {
    let targets = takeover_targets_for(&DjMessage::SetFxParameter {
        deck: 1,
        parameter: FxParameter::FlangerWet,
        value: 0.5,
    });

    assert_eq!(targets, vec![MidiTarget::FxFlangerWet { deck: 1 }]);

    let targets = takeover_targets_for(&DjMessage::SetFxParameter {
        deck: 0,
        parameter: FxParameter::PhaserWet,
        value: 0.5,
    });

    assert_eq!(targets, vec![MidiTarget::FxPhaserWet { deck: 0 }]);
}

#[test]
fn the_other_parameters_of_the_effects_need_no_takeover() {
    // Only the wet mixes have a knob on a controller; the rate, the
    // depth and the feedback do not.
    let targets = takeover_targets_for(&DjMessage::SetFxParameter {
        deck: 0,
        parameter: FxParameter::FlangerRate,
        value: 1.0,
    });

    assert!(targets.is_empty());
}

#[test]
fn the_targets_are_offered_for_every_deck() {
    let targets = MidiTarget::all();

    for deck in 0..crate::dj::DECK_COUNT {
        assert!(targets.contains(&MidiTarget::FxFlangerWet { deck }));
        assert!(targets.contains(&MidiTarget::FxPhaserWet { deck }));
    }
}
