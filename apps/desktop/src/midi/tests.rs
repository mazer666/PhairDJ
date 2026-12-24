// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/tests.rs — the tests of the MIDI hub.
//!
//! The tests cover the three parts of the MIDI integration that do not
//! need a controller: the reading of the packets, the binding of the
//! controls to the studio and the soft takeover that keeps a hardware
//! fader from fighting with a software fader.

use std::time::Instant;

use phairdj_audio::CrossfaderCurve;
use phairdj_midi::parse_event;

use crate::dj::{DjMessage, DjState};
use crate::midi::binding::{BindingKind, MidiBinding};
use crate::midi::controls::{
    MidiControlMap, MidiTarget, SoftTakeover, TargetGroup, TAKEOVER_TOLERANCE,
};
use crate::midi::map::MidiMap;
use crate::midi::{dj_message_for, takeover_targets_for, MidiHub};

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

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
        dj_message_for(&studio(), &target, 0.0),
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
        dj_message_for(&studio(), &target, value),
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
// The performance targets
// ---------------------------------------------------------------------------

#[test]
fn the_labels_of_the_performance_targets_name_the_deck_and_the_pad() {
    assert_eq!(
        MidiTarget::HotCue { deck: 0, slot: 0 }.label(),
        "Hot cue 1 A"
    );
    assert_eq!(
        MidiTarget::HotCue { deck: 1, slot: 3 }.label(),
        "Hot cue 4 B"
    );
    assert_eq!(
        MidiTarget::BeatJump { deck: 0, beats: -1 }.label(),
        "Beat jump -1 A"
    );
    assert_eq!(
        MidiTarget::BeatJump { deck: 1, beats: 1 }.label(),
        "Beat jump +1 B"
    );
    assert_eq!(MidiTarget::LoopToggle4 { deck: 0 }.label(), "Loop 4-beat A");
    assert_eq!(MidiTarget::FxMix { deck: 1 }.label(), "FX mix B");
}

#[test]
fn a_hot_cue_pad_is_driven_by_a_key() {
    let target = MidiTarget::HotCue { deck: 1, slot: 2 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::HotCuePad { deck: 1, slot: 2 })
    ));
    // The pad carries no value: the hardware cannot fight with the
    // software about it.
    assert!(!target.is_continuous());
}

#[test]
fn a_beat_jump_is_driven_by_a_key() {
    let target = MidiTarget::BeatJump { deck: 0, beats: -1 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::BeatJump { deck: 0, beats: -1 })
    ));
    assert!(!target.is_continuous());
}

#[test]
fn the_four_beat_loop_of_a_deck_is_driven_by_a_key() {
    let target = MidiTarget::LoopToggle4 { deck: 1 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::SetLoopBeats { deck: 1, beats: 4 })
    ));
    assert!(!target.is_continuous());
}

#[test]
fn the_slip_mode_of_a_deck_is_driven_by_a_key() {
    let target = MidiTarget::SlipToggle { deck: 1 };

    assert_eq!(target.label(), "Slip B");
    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::ToggleSlip { deck: 1 })
    ));
    // The slip mode carries no value: the hardware cannot fight with
    // the software about it.
    assert!(!target.is_continuous());
}

#[test]
fn the_slip_mode_of_a_deck_is_a_button_of_the_decks() {
    let target = MidiTarget::SlipToggle { deck: 0 };

    assert_eq!(target.deck(), Some(0));
    assert_eq!(
        target.group(),
        crate::midi::controls::TargetGroup::CuesAndFx
    );
    assert_eq!(
        target.expected_binding(),
        crate::midi::binding::BindingKind::Note
    );
}

#[test]
fn the_slip_mode_of_every_deck_is_offered_to_the_user() {
    let targets = MidiTarget::all();

    assert!(targets.contains(&MidiTarget::SlipToggle { deck: 0 }));
    assert!(targets.contains(&MidiTarget::SlipToggle { deck: 1 }));
}

#[test]
fn the_mix_of_the_effect_rack_is_a_continuous_control() {
    let target = MidiTarget::FxMix { deck: 0 };

    assert!(target.is_continuous());
    assert_eq!(target.software_range(), (0.0, 1.0));
    assert!(matches!(
        dj_message_for(&studio(), &target, 0.25),
        Some(DjMessage::SetFxMix { deck: 0, value }) if (value - 0.25).abs() < 0.0001
    ));
}

#[test]
fn a_change_of_the_mix_arms_the_takeover_of_the_mix() {
    let targets = takeover_targets_for(&DjMessage::SetFxMix {
        deck: 1,
        value: 0.4,
    });
    assert_eq!(targets, vec![MidiTarget::FxMix { deck: 1 }]);
}

#[test]
fn the_hardware_may_not_jump_the_mix_of_the_rack() {
    let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);
    let target = MidiTarget::FxMix { deck: 0 };

    // The software stands at 0.8, the hardware at 0.2: the hardware is
    // ignored until it reaches the value of the software.
    assert!(!takeover.accepts(target, 0.2, 0.8));
    assert!(takeover.accepts(target, 0.8, 0.8));
}

// ---------------------------------------------------------------------------
// The latency of the dispatch (MIDI-005)
// ---------------------------------------------------------------------------

/// The number of the events of the measurement.
///
/// The requirement MIDI-005 names a stream of ten thousand events.
const MEASURED_EVENTS: usize = 10_000;

/// The budget of the dispatch latency at the 99th percentile.
///
/// The budget is the one of MIDI-005: five milliseconds from the event
/// to the setter of the engine.
const DISPATCH_P99_BUDGET_NS: u128 = 5_000_000;

#[test]
fn the_dispatch_of_ten_thousand_events_stays_inside_the_budget() {
    // The measurement covers the work the window does with an event:
    // the lookup of the target in the map, the rule of the soft
    // takeover and the building of the message for the studio.
    //
    // The measurement covers the path inside the desktop shell.  The
    // part of the latency that the operating system and the audio
    // device add is not part of it: it needs the reference host and a
    // real controller, and it is measured on the hardware.
    let map = MidiMap::shipped_defaults();
    let mut takeover = SoftTakeover::new(TAKEOVER_TOLERANCE);

    // The stream alternates between a key that drives a trigger and a
    // control that drives a continuous target, so that both paths of
    // the dispatch are measured.
    let trigger = parse_event(&[0x90, 36, 0x7F]).expect("the packet is a note on");
    let continuous = parse_event(&[0xB0, 0x01, 0x40]).expect("the packet is a control change");

    // The takeover of the continuous control is done before the
    // measurement starts, so that every event of the stream reaches
    // the studio.
    let continuous_target = MidiTarget::Fader { deck: 0 };
    assert!(takeover.accepts(continuous_target, 64.0 / 127.0, 0.5));

    // The studio is built before the measurement starts: the mapping of
    // a target reads the state of the studio, and the building of a
    // studio is not part of the dispatch of a MIDI event.
    let state = studio();

    let mut durations_ns: Vec<u128> = Vec::with_capacity(MEASURED_EVENTS);
    let mut applied = 0usize;

    let stream_start = Instant::now();

    for index in 0..MEASURED_EVENTS {
        let event = if index % 2 == 0 {
            &trigger
        } else {
            &continuous
        };

        let start = Instant::now();

        let mut message = None;
        if let Some(target) = map.controls().target_for(event) {
            let hardware = event.normalized_value();

            if target.is_continuous() {
                let software = target.hardware_value(0.5);
                if takeover.accepts(target, hardware, software) {
                    message = dj_message_for(&state, &target, target.software_value(hardware));
                }
            } else {
                message = dj_message_for(&studio(), &target, 0.0);
            }
        }

        let elapsed = start.elapsed().as_nanos();
        durations_ns.push(elapsed);

        if message.is_some() {
            applied += 1;
        }
    }

    let stream_ns = stream_start.elapsed().as_nanos();

    // No event of the stream was dropped (MIDI-005, criterion 3).
    assert_eq!(
        applied, MEASURED_EVENTS,
        "every event of the stream reached the studio"
    );

    durations_ns.sort_unstable();
    let median = durations_ns[MEASURED_EVENTS / 2];
    let p99 = durations_ns[MEASURED_EVENTS * 99 / 100];
    let mean = stream_ns / MEASURED_EVENTS as u128;

    println!(
        "MIDI-005: the dispatch of {MEASURED_EVENTS} events took {stream_ns} ns in total, \
         {mean} ns per event on the average, {median} ns in the middle and {p99} ns at the \
         99th percentile (measured inside the desktop shell; the clock itself costs about as \
         much as the measured work)."
    );

    assert!(
        p99 <= DISPATCH_P99_BUDGET_NS,
        "the 99th percentile of the dispatch is {p99} ns, the budget is {DISPATCH_P99_BUDGET_NS} ns"
    );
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
        dj_message_for(&studio(), &target, 0.0),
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
        dj_message_for(&studio(), &target, 1.0),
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

// ---------------------------------------------------------------------------
// The pads of the performance sampler
// ---------------------------------------------------------------------------

#[test]
fn a_sampler_pad_is_triggered_by_a_note() {
    let target = MidiTarget::SamplerPad { slot: 2 };

    assert_eq!(target.label(), "Sampler pad 3");
    assert!(!target.is_continuous());
    assert_eq!(target.deck(), None);
    assert_eq!(target.group(), crate::midi::controls::TargetGroup::Sampler);
    assert!(matches!(
        dj_message_for(&studio(), &target, 0.0),
        Some(DjMessage::TriggerSample { slot: 2 })
    ));
}

#[test]
fn every_pad_of_the_sampler_is_offered_to_the_user() {
    let targets = MidiTarget::all();

    for slot in 0..crate::dj::SAMPLER_SLOT_COUNT {
        assert!(targets.contains(&MidiTarget::SamplerPad { slot: slot as u8 }));
    }
}

#[test]
fn a_sampler_pad_is_learned_from_a_note() {
    let mut map = MidiMap::shipped_defaults();
    let target = MidiTarget::SamplerPad { slot: 0 };

    map.arm_learn(target);
    let event = parse_event(&[0x90, 40, 0x7F]).expect("the packet is a note on");
    let learned = map.learn_from_message(&event);

    assert_eq!(
        learned,
        Some((
            target,
            MidiBinding::Note {
                channel: 1,
                note: 40
            }
        ))
    );
    assert_eq!(
        map.controls().binding_for(target),
        Some(MidiBinding::Note {
            channel: 1,
            note: 40
        })
    );
}

#[test]
fn the_curve_cycle_is_a_trigger_of_the_mixer() {
    let target = MidiTarget::CrossfaderCurveCycle;

    assert!(!target.is_continuous(), "the cycle carries no value");
    assert_eq!(target.expected_binding(), BindingKind::Note);
    assert_eq!(target.group(), TargetGroup::Mixer);
    assert_eq!(target.deck(), None);
    assert!(
        MidiTarget::all().contains(&target),
        "the target is offered to the user"
    );
}

#[test]
fn the_cycle_of_the_curve_walks_through_the_curves_of_the_mixer() {
    // The cycle: equal power, linear, scratch cut, equal power again.
    let mut state = studio();
    let target = MidiTarget::CrossfaderCurveCycle;

    assert_eq!(state.crossfader_curve(), CrossfaderCurve::ConstantPower);

    for expected in [
        CrossfaderCurve::Linear,
        CrossfaderCurve::ScratchCut,
        CrossfaderCurve::ConstantPower,
    ] {
        let message = dj_message_for(&state, &target, 0.0).expect("the trigger drives the studio");
        assert!(
            matches!(message, DjMessage::SetCrossfaderCurve(curve) if curve == expected),
            "the cycle follows the curve of the studio"
        );

        let _ = crate::dj::update(&mut state, message);
        assert_eq!(state.crossfader_curve(), expected);
    }
}
