// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/fx_tests.rs — the tests of the MIDI targets of the effect rack.
//!
//! The rack of a deck carries four effects: the echo, the reverb, the
//! flanger and the phaser.  Every value of the rack that a controller
//! can drive is a target of the MIDI learn: the slot that is in front of
//! the deck, the wet mixes, the rate, the depth and the feedback of the
//! modulated effects, the feedback of the echo and the decay of the
//! reverb.
//!
//! All of them but the slot cycle are continuous controls: a knob of
//! the controller moves the value, so they need the soft takeover
//! (MIDI-007).  The tests cover the three things the targets have to get
//! right:
//!
//!   * the target drives the message of the studio that moves the
//!     value,
//!   * the range of the target is the range of the value,
//!   * the takeover of the target is armed when the software moves the
//!     value.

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
fn the_other_parameters_of_the_effects_arm_their_own_takeover() {
    // The rate, the depth and the feedback of the modulated effects are
    // continuous targets now: a knob of the controller moves them, so
    // they need the soft takeover like every other knob.
    let targets = takeover_targets_for(&DjMessage::SetFxParameter {
        deck: 0,
        parameter: FxParameter::FlangerRate,
        value: 1.0,
    });

    assert_eq!(targets, vec![MidiTarget::FxFlangerRate { deck: 0 }]);

    let targets = takeover_targets_for(&DjMessage::SetFxParameter {
        deck: 1,
        parameter: FxParameter::PhaserFeedback,
        value: 0.5,
    });

    assert_eq!(targets, vec![MidiTarget::FxPhaserFeedback { deck: 1 }]);
}

#[test]
fn the_feedback_of_the_echo_and_the_decay_of_the_reverb_arm_their_takeover() {
    let targets = takeover_targets_for(&DjMessage::SetFxEchoFeedback {
        deck: 0,
        value: 0.4,
    });

    assert_eq!(targets, vec![MidiTarget::FxEchoFeedback { deck: 0 }]);

    let targets = takeover_targets_for(&DjMessage::SetFxReverbDecay {
        deck: 1,
        value: 0.8,
    });

    assert_eq!(targets, vec![MidiTarget::FxReverbDecay { deck: 1 }]);
}

#[test]
fn a_knob_of_the_controller_drives_the_modulation_of_the_flanger() {
    let target = MidiTarget::FxFlangerRate { deck: 0 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 2.0),
        Some(DjMessage::SetFxParameter {
            deck: 0,
            parameter: FxParameter::FlangerRate,
            value: 2.0
        })
    ));

    let target = MidiTarget::FxFlangerDepth { deck: 1 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.25),
        Some(DjMessage::SetFxParameter {
            deck: 1,
            parameter: FxParameter::FlangerDepth,
            value: 0.25
        })
    ));
}

#[test]
fn a_knob_of_the_controller_drives_the_feedback_of_the_echo() {
    let target = MidiTarget::FxEchoFeedback { deck: 1 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.35),
        Some(DjMessage::SetFxEchoFeedback {
            deck: 1,
            value: 0.35
        })
    ));
}

#[test]
fn a_knob_of_the_controller_drives_the_decay_of_the_reverb() {
    let target = MidiTarget::FxReverbDecay { deck: 0 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.6),
        Some(DjMessage::SetFxReverbDecay {
            deck: 0,
            value: 0.6
        })
    ));
}

#[test]
fn the_rate_of_the_modulation_is_scaled_onto_the_range_of_the_engine() {
    // The knob of the controller stands from zero to one; the rate of the
    // modulation runs from 0.05 to 8 hertz.
    let target = MidiTarget::FxFlangerRate { deck: 0 };

    assert_eq!(
        target.software_range(),
        (
            crate::dj::MODULATION_RATE_MIN_HZ,
            crate::dj::MODULATION_RATE_MAX_HZ
        )
    );
    assert!((target.software_value(0.0) - 0.05).abs() < 1e-6);
    assert!((target.software_value(1.0) - 8.0).abs() < 1e-6);
    assert!((target.software_value(0.5) - 4.025).abs() < 1e-6);
}

#[test]
fn the_depth_and_the_feedback_are_scaled_onto_their_own_range() {
    let target = MidiTarget::FxFlangerDepth { deck: 0 };

    assert_eq!(
        target.software_range(),
        (0.0, crate::dj::MODULATION_DEPTH_MAX)
    );

    let target = MidiTarget::FxPhaserFeedback { deck: 0 };

    assert_eq!(
        target.software_range(),
        (0.0, crate::dj::MODULATION_FEEDBACK_MAX)
    );

    let target = MidiTarget::FxEchoFeedback { deck: 0 };

    assert_eq!(target.software_range(), (0.0, crate::dj::ECHO_FEEDBACK_MAX));

    let target = MidiTarget::FxReverbDecay { deck: 0 };

    assert_eq!(target.software_range(), (0.0, crate::dj::REVERB_DECAY_MAX));
}

#[test]
fn a_button_of_the_controller_cycles_through_the_effects_of_the_rack() {
    let mut state = studio();
    let target = MidiTarget::FxSlotCycle { deck: 0 };

    // The rack starts with the echo in front; the button walks through
    // the reverb, the flanger and the phaser and back to the echo.
    assert!(matches!(
        dj_message_for(&state, &target, 0.0),
        Some(DjMessage::SelectFxSlot {
            deck: 0,
            slot: crate::dj::FxSlot::Reverb
        })
    ));

    let _ = crate::dj::update(
        &mut state,
        DjMessage::SelectFxSlot {
            deck: 0,
            slot: crate::dj::FxSlot::Phaser,
        },
    );

    assert!(matches!(
        dj_message_for(&state, &target, 0.0),
        Some(DjMessage::SelectFxSlot {
            deck: 0,
            slot: crate::dj::FxSlot::Echo
        })
    ));
}

#[test]
fn the_slot_cycle_is_a_trigger_and_the_values_are_knobs() {
    assert!(!MidiTarget::FxSlotCycle { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxFlangerRate { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxFlangerDepth { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxFlangerFeedback { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxPhaserRate { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxPhaserDepth { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxPhaserFeedback { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxEchoFeedback { deck: 0 }.is_continuous());
    assert!(MidiTarget::FxReverbDecay { deck: 0 }.is_continuous());
}

#[test]
fn the_targets_are_offered_for_every_deck() {
    let targets = MidiTarget::all();

    for deck in 0..crate::dj::DECK_COUNT {
        assert!(targets.contains(&MidiTarget::FxFlangerWet { deck }));
        assert!(targets.contains(&MidiTarget::FxPhaserWet { deck }));
        assert!(targets.contains(&MidiTarget::FxSlotCycle { deck }));
        assert!(targets.contains(&MidiTarget::FxFlangerRate { deck }));
        assert!(targets.contains(&MidiTarget::FxFlangerDepth { deck }));
        assert!(targets.contains(&MidiTarget::FxFlangerFeedback { deck }));
        assert!(targets.contains(&MidiTarget::FxPhaserRate { deck }));
        assert!(targets.contains(&MidiTarget::FxPhaserDepth { deck }));
        assert!(targets.contains(&MidiTarget::FxPhaserFeedback { deck }));
        assert!(targets.contains(&MidiTarget::FxEchoFeedback { deck }));
        assert!(targets.contains(&MidiTarget::FxReverbDecay { deck }));
    }
}
