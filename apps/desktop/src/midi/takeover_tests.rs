// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/takeover_tests.rs — the soft takeover of every continuous
//! control (MIDI-007, criterion C4).
//!
//! The criterion C4 asks for the takeover of **every** continuous
//! control of the reference profile, not only for the three that the
//! first tests of the takeover named.  The tests of this file
//! enumerate the continuous controls of the `ddj_flx4_style` preset and
//! prove, for every one of them, that
//!
//!   * the movement of the software arms the takeover of exactly that
//!     control;
//!   * a hardware value away from the value of the software is refused;
//!   * the takeover ends when the hardware crosses the value of the
//!     software, and not before.
//!
//! The values are the normalised ones of the takeover: the hardware
//! value and the value of the software both run from zero to one, the
//! way the dispatch of the window uses them.

use crate::dj::DjState;
use crate::midi::binding::MidiBinding;
use crate::midi::controls::{MidiTarget, SoftTakeover, TAKEOVER_TOLERANCE};
use crate::midi::profile::ControllerPreset;
use crate::midi::{dj_message_for, takeover_targets_for};

/// The number of the continuous controls of the reference profile.
///
/// The preset binds eighteen continuous controls to every deck and the
/// two controls of the mixer of the studio: the crossfader and the cue
/// mix.
const CONTINUOUS_CONTROLS: usize = 38;

/// The value of the software the takeover is tested against.
///
/// The value stands in the middle of the upper half of the travel, so
/// that the hardware has a value below it and a value above it.
const SOFTWARE_VALUE: f32 = 0.7;

/// The value of the hardware that is away from the value of the
/// software.
const HARDWARE_BELOW: f32 = 0.2;

/// The value of the hardware that has crossed the value of the
/// software.
const HARDWARE_ABOVE: f32 = 0.9;

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

/// The continuous controls of the reference profile.
///
/// The list is read from the bindings of the preset: a continuous
/// control is bound to a control change of the controller.
fn continuous_targets() -> Vec<MidiTarget> {
    let map = ControllerPreset::DdjFlx4Style.bindings();
    let mut targets: Vec<MidiTarget> = map
        .assignments()
        .into_iter()
        .filter(|(_, binding)| matches!(binding, MidiBinding::ControlChange { .. }))
        .map(|(target, _)| target)
        .filter(|target| target.is_continuous())
        .collect();
    targets.sort();
    targets.dedup();
    targets
}

/// The control changes of the reference profile.
fn control_bindings() -> Vec<(MidiTarget, MidiBinding)> {
    ControllerPreset::DdjFlx4Style
        .bindings()
        .assignments()
        .into_iter()
        .filter(|(_, binding)| matches!(binding, MidiBinding::ControlChange { .. }))
        .collect()
}

#[test]
fn the_reference_profile_binds_thirty_eight_continuous_controls() {
    let targets = continuous_targets();

    assert_eq!(
        targets.len(),
        CONTINUOUS_CONTROLS,
        "the reference profile must bind every continuous control"
    );

    for target in &targets {
        assert!(
            target.is_continuous(),
            "{} is bound as a continuous control but is not one",
            target.label()
        );
    }
}

#[test]
fn every_continuous_control_of_the_profile_needs_the_takeover() {
    // The controls of the preset are the controls of the controller;
    // every one of them carries a value and therefore needs the soft
    // takeover.
    let bindings = control_bindings();

    assert_eq!(
        bindings.len(),
        CONTINUOUS_CONTROLS,
        "the reference profile must bind every continuous control"
    );

    for (target, _) in &bindings {
        assert!(
            target.is_continuous(),
            "{} is bound as a continuous control but is not one",
            target.label()
        );
    }
}

#[test]
fn the_movement_of_the_software_arms_the_takeover_of_every_continuous_control() {
    for target in continuous_targets() {
        let message = dj_message_for(&studio(), &target, target.software_value(SOFTWARE_VALUE))
            .unwrap_or_else(|| panic!("{} drives a message of the studio", target.label()));

        let armed = takeover_targets_for(&message);

        assert!(
            armed.contains(&target),
            "the movement of the software does not arm the takeover of {}",
            target.label()
        );
    }
}

#[test]
fn the_hardware_of_every_continuous_control_waits_for_the_value_of_the_software() {
    for target in continuous_targets() {
        let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);

        takeover.arm(target);
        assert!(
            takeover.is_pending(&target),
            "the takeover of {} was not armed",
            target.label()
        );

        // The hardware stands away from the value of the software: it
        // may not drive the parameter.
        assert!(
            !takeover.accepts(target, HARDWARE_BELOW, SOFTWARE_VALUE),
            "the hardware jumped the value of the software of {}",
            target.label()
        );
        assert!(
            takeover.is_pending(&target),
            "the takeover of {} ended before the hardware crossed",
            target.label()
        );

        // The hardware moves further away: it is still refused.
        assert!(
            !takeover.accepts(target, 0.05, SOFTWARE_VALUE),
            "the hardware jumped the value of the software of {}",
            target.label()
        );
        assert!(takeover.is_pending(&target));

        // The hardware crosses the value of the software: from now on
        // it drives the parameter.
        assert!(
            takeover.accepts(target, HARDWARE_ABOVE, SOFTWARE_VALUE),
            "the hardware that crossed the value of the software of {} was refused",
            target.label()
        );
        assert!(
            !takeover.is_pending(&target),
            "the takeover of {} did not end when the hardware crossed",
            target.label()
        );
    }
}

#[test]
fn the_hardware_of_every_continuous_control_may_drive_it_when_it_reaches_the_value() {
    for target in continuous_targets() {
        let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);

        takeover.arm(target);

        // The hardware reaches the value of the software: it may drive
        // the parameter without crossing it.
        assert!(
            takeover.accepts(target, SOFTWARE_VALUE, SOFTWARE_VALUE),
            "the hardware that reached the value of the software of {} was refused",
            target.label()
        );
        assert!(!takeover.is_pending(&target));
    }
}

#[test]
fn the_takeover_of_one_control_does_not_free_another() {
    let targets = continuous_targets();
    let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);

    for target in &targets {
        takeover.arm(*target);
    }

    assert_eq!(takeover.pending_targets().len(), CONTINUOUS_CONTROLS);

    // One control crosses the value of the software: the other ones
    // keep waiting.
    let first = targets[0];
    assert!(!takeover.accepts(first, HARDWARE_BELOW, SOFTWARE_VALUE));
    assert!(takeover.accepts(first, HARDWARE_ABOVE, SOFTWARE_VALUE));

    assert_eq!(takeover.pending_targets().len(), CONTINUOUS_CONTROLS - 1);
    for target in &targets[1..] {
        assert!(
            takeover.is_pending(target),
            "the takeover of {} ended with the takeover of another control",
            target.label()
        );
    }
}
