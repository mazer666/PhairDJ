// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/filter_tests.rs — the tests of the MIDI target of the resonance
//! of the filter.
//!
//! The resonance is a continuous control: a knob of the controller
//! moves it, so it needs the soft takeover (MIDI-007).  The tests cover
//! the three things the target has to get right:
//!
//!   * the target drives the message of the studio that moves the
//!     resonance,
//!   * the range of the target is the range of the resonance,
//!   * the takeover of the target is armed when the software moves the
//!     resonance.

use crate::dj::{DjMessage, DjState, MAX_FILTER_RESONANCE, MIN_FILTER_RESONANCE};
use crate::midi::controls::MidiTarget;
use crate::midi::{dj_message_for, takeover_targets_for};

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

#[test]
fn a_knob_of_the_controller_drives_the_resonance_of_the_filter() {
    let target = MidiTarget::FilterResonance { deck: 0 };

    assert!(matches!(
        dj_message_for(&studio(), &target, 4.5),
        Some(DjMessage::SetFilterResonance {
            deck: 0,
            resonance: 4.5
        })
    ));
}

#[test]
fn the_resonance_is_a_continuous_control() {
    let target = MidiTarget::FilterResonance { deck: 1 };

    assert!(target.is_continuous());
    assert_eq!(target.deck(), Some(1));
}

#[test]
fn the_range_of_the_target_is_the_range_of_the_resonance() {
    let target = MidiTarget::FilterResonance { deck: 0 };

    assert_eq!(
        target.software_range(),
        (MIN_FILTER_RESONANCE, MAX_FILTER_RESONANCE)
    );
}

#[test]
fn the_value_of_the_hardware_is_scaled_into_the_range() {
    let target = MidiTarget::FilterResonance { deck: 0 };

    assert!((target.software_value(0.0) - MIN_FILTER_RESONANCE).abs() < 1e-6);
    assert!((target.software_value(1.0) - MAX_FILTER_RESONANCE).abs() < 1e-6);
    assert!((target.software_value(0.5) - 5.25).abs() < 1e-6);
}

#[test]
fn the_hardware_value_is_the_way_back() {
    let target = MidiTarget::FilterResonance { deck: 0 };

    assert!((target.hardware_value(MIN_FILTER_RESONANCE) - 0.0).abs() < 1e-6);
    assert!((target.hardware_value(MAX_FILTER_RESONANCE) - 1.0).abs() < 1e-6);
}

#[test]
fn the_target_is_offered_for_every_deck() {
    let targets = MidiTarget::all();

    for deck in 0..crate::dj::DECK_COUNT {
        assert!(targets.contains(&MidiTarget::FilterResonance { deck }));
    }
}

#[test]
fn the_takeover_of_the_resonance_is_armed_when_the_software_moves_it() {
    let targets = takeover_targets_for(&DjMessage::SetFilterResonance {
        deck: 0,
        resonance: 2.0,
    });

    assert_eq!(targets, vec![MidiTarget::FilterResonance { deck: 0 }]);
}

#[test]
fn the_takeover_of_the_resonance_is_armed_when_the_filter_is_reset() {
    let targets = takeover_targets_for(&DjMessage::ResetFilter(1));

    assert!(targets.contains(&MidiTarget::Filter { deck: 1 }));
    assert!(targets.contains(&MidiTarget::FilterResonance { deck: 1 }));
}
