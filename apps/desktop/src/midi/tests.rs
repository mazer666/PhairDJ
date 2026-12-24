// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/tests.rs — the tests of the MIDI hub.
//!
//! The tests cover the three parts of the MIDI integration that do not
//! need a controller: the reading of the packets, the binding of the
//! controls to the studio and the soft takeover that keeps a hardware
//! fader from fighting with a software fader.

use phairdj_midi::parse_event;

use crate::dj::DjMessage;
use crate::midi::controls::{MidiControlMap, MidiTarget, SoftTakeover, TAKEOVER_TOLERANCE};
use crate::midi::{dj_message_for, takeover_targets_for, MidiHub};

// ---------------------------------------------------------------------------
// The packets of the controller
// ---------------------------------------------------------------------------

#[test]
fn a_key_press_is_read_and_drives_the_transport() {
    // The bytes of the first pad of the shipped map: a key on channel 1.
    let event = parse_event(&[0x90, 36, 0x7F]).expect("the packet is a note on");

    let map = MidiControlMap::shipped_defaults();
    let target = map.target_for(&event).expect("the key is bound");

    assert_eq!(target, MidiTarget::TogglePlay { deck: 0 });
    assert!(matches!(
        dj_message_for(&target, 0.0),
        Some(DjMessage::TogglePlay { deck: 0 })
    ));
}

#[test]
fn a_fader_of_the_controller_drives_the_fader_of_the_deck() {
    // A control change on channel 1, control 1: the fader of deck A.
    let event = parse_event(&[0xB0, 0x01, 0x40]).expect("the packet is a control change");

    let map = MidiControlMap::shipped_defaults();
    let target = map.target_for(&event).expect("the control is bound");

    assert_eq!(target, MidiTarget::Fader { deck: 0 });

    let value = target.software_value(event.normalized_value());
    assert!((value - 64.0 / 127.0).abs() < 1e-6);

    assert!(matches!(
        dj_message_for(&target, value),
        Some(DjMessage::SetFader { deck: 0, .. })
    ));
}

#[test]
fn a_key_that_is_not_bound_drives_nothing() {
    let event = parse_event(&[0x90, 60, 0x7F]).expect("the packet is a note on");
    assert!(MidiControlMap::shipped_defaults()
        .target_for(&event)
        .is_none());
}

#[test]
fn a_released_key_drives_nothing() {
    let event = parse_event(&[0x80, 36, 0x00]).expect("the packet is a note off");
    assert!(MidiControlMap::shipped_defaults()
        .target_for(&event)
        .is_none());
}

// ---------------------------------------------------------------------------
// The soft takeover
// ---------------------------------------------------------------------------

#[test]
fn the_hardware_may_not_jump_the_value_of_the_software() {
    let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);
    let target = MidiTarget::Fader { deck: 0 };

    // The software stands at 0.8, the hardware at 0.2: the hardware is
    // ignored.
    assert!(!takeover.accepts(target, 0.2, 0.8));
    // The hardware moves further away: it is still ignored.
    assert!(!takeover.accepts(target, 0.1, 0.8));
    // The hardware crosses the value of the software: it may drive it.
    assert!(takeover.accepts(target, 0.9, 0.8));
}

#[test]
fn the_hardware_may_drive_the_parameter_when_it_reaches_it() {
    let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);
    let target = MidiTarget::Fader { deck: 0 };

    assert!(!takeover.accepts(target, 0.5, 0.8));
    assert!(takeover.accepts(target, 0.8, 0.8));
    assert!(!takeover.is_pending(&target));
}

#[test]
fn the_takeover_is_armed_again_when_the_software_moves() {
    let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);
    let target = MidiTarget::Fader { deck: 0 };

    // The hardware reaches the value of the software and may drive it.
    assert!(takeover.accepts(target, 0.8, 0.8));

    // The software moves the fader to 0.2: the hardware is ignored
    // again until it reaches the new value.
    takeover.arm(target);
    assert!(takeover.is_pending(&target));
    assert!(!takeover.accepts(target, 0.85, 0.2));
    assert!(takeover.accepts(target, 0.2, 0.2));
}

#[test]
fn a_change_of_the_software_names_the_control_to_arm() {
    let targets = takeover_targets_for(&DjMessage::SetFader {
        deck: 1,
        value: 0.5,
    });
    assert_eq!(targets, vec![MidiTarget::Fader { deck: 1 }]);

    let targets = takeover_targets_for(&DjMessage::SetEq {
        deck: 0,
        band: 2,
        gain: 1.5,
    });
    assert_eq!(targets, vec![MidiTarget::Eq { deck: 0, band: 2 }]);

    let targets = takeover_targets_for(&DjMessage::SetCrossfader { value: 0.5 });
    assert_eq!(targets, vec![MidiTarget::Crossfader]);

    // A message that moves no continuous parameter arms nothing.
    let targets = takeover_targets_for(&DjMessage::TogglePlay { deck: 0 });
    assert!(targets.is_empty());
}

// ---------------------------------------------------------------------------
// The hub
// ---------------------------------------------------------------------------

#[test]
fn the_hub_starts_without_a_device() {
    let hub = MidiHub::new();

    assert!(hub.devices().is_empty());
    assert!(hub.connected().is_none());
    assert!(hub.last_error().is_none());
    assert!(hub.status_text().contains("No device"));
}

#[test]
fn the_shipped_bindings_cover_the_transport_and_the_faders() {
    let hub = MidiHub::new();
    let bindings = hub.bindings();

    // Ten keys and sixteen controls of the shipped map (incl. cue bus
    // and the two trims).
    assert_eq!(bindings.len(), 26);
    assert!(bindings
        .iter()
        .any(|line| line.contains("Play/Pause A") && line.contains("key 36")));
}

#[test]
fn a_key_drives_the_key_lock_of_a_deck() {
    // The bytes of the key that is bound to the key lock of deck A.
    let event = parse_event(&[0x90, 44, 0x7F]).expect("the packet is a note on");

    let map = MidiControlMap::shipped_defaults();
    let target = map.target_for(&event).expect("the key is bound");

    assert_eq!(target, MidiTarget::KeyLock { deck: 0 });
    assert!(matches!(
        dj_message_for(&target, 0.0),
        Some(DjMessage::ToggleKeyLock(0))
    ));
}

#[test]
fn the_key_lock_is_a_trigger_and_needs_no_takeover() {
    // The key lock carries no value: the hardware cannot fight with the
    // software about it.
    assert!(!MidiTarget::KeyLock { deck: 0 }.is_continuous());

    let targets = takeover_targets_for(&DjMessage::ToggleKeyLock(0));
    assert!(targets.is_empty());
}

// ---------------------------------------------------------------------------
// The channel trim
// ---------------------------------------------------------------------------

#[test]
fn a_control_drives_the_trim_of_a_deck() {
    // The bytes of the control that is bound to the trim of deck A.
    let event = parse_event(&[0xB0, 15, 0x7F]).expect("the packet is a control change");

    let map = MidiControlMap::shipped_defaults();
    let target = map.target_for(&event).expect("the control is bound");

    assert_eq!(target, MidiTarget::Trim { deck: 0 });
    assert!(matches!(
        dj_message_for(&target, 1.0),
        Some(DjMessage::SetTrim { deck: 0, value })
            if (value - 1.0).abs() < 0.0001
    ));
}

#[test]
fn the_trim_is_a_continuous_control() {
    assert!(MidiTarget::Trim { deck: 0 }.is_continuous());

    // The range of the trim is the range of the engine.
    assert_eq!(
        MidiTarget::Trim { deck: 0 }.software_range(),
        (crate::dj::MIN_TRIM, crate::dj::MAX_TRIM)
    );

    // The middle of the knob is the gain of one.
    let target = MidiTarget::Trim { deck: 0 };
    let middle = target.software_value(0.5);
    assert!((middle - 1.125).abs() < 0.0001);
}

#[test]
fn a_change_of_the_trim_arms_the_takeover_of_the_trim() {
    let targets = takeover_targets_for(&DjMessage::SetTrim {
        deck: 1,
        value: 1.2,
    });
    assert_eq!(targets, vec![MidiTarget::Trim { deck: 1 }]);

    let targets = takeover_targets_for(&DjMessage::ResetDeckTrim(1));
    assert_eq!(targets, vec![MidiTarget::Trim { deck: 1 }]);
}

#[test]
fn the_hardware_may_not_jump_the_trim_of_the_software() {
    let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);
    let target = MidiTarget::Trim { deck: 0 };

    // The software stands at 0.5 of its range, the hardware at 0.2: the
    // hardware is ignored until it reaches the value of the software.
    assert!(!takeover.accepts(target, 0.2, 0.5));
    assert!(takeover.accepts(target, 0.5, 0.5));
}
