// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! midi/focus_tests.rs — the tests of the focus of the studio in the
//! MIDI integration.
//!
//! The focus of the studio is a trigger: the button of the controller
//! moves the focus to the other deck, so that the library and the deck
//! agree on the deck the DJ works with.

use crate::dj::{DjMessage, DjState};
use crate::midi::binding::BindingKind;
use crate::midi::controls::{MidiTarget, TargetGroup};
use crate::midi::dj_message_for;

/// A studio without an engine, for the mapping of the targets.
fn studio() -> DjState {
    DjState::without_engine()
}

#[test]
fn the_focus_is_a_trigger_of_the_studio() {
    let target = MidiTarget::FocusDeckToggle;

    assert!(!target.is_continuous(), "the focus carries no value");
    assert_eq!(target.expected_binding(), BindingKind::Note);
    assert_eq!(target.group(), TargetGroup::Mixer);
    assert_eq!(target.deck(), None, "the focus belongs to no deck");
    assert!(
        MidiTarget::all().contains(&target),
        "the target is offered to the user"
    );
}

#[test]
fn the_button_of_the_controller_moves_the_focus_to_the_other_deck() {
    let mut state = studio();
    let target = MidiTarget::FocusDeckToggle;

    assert_eq!(state.focused_deck(), 0);

    let message = dj_message_for(&state, &target, 0.0).expect("the trigger drives the studio");
    assert!(matches!(message, DjMessage::ToggleFocusedDeck));

    let _ = crate::dj::update(&mut state, message);
    assert_eq!(state.focused_deck(), 1, "the focus moved to deck B");
}
