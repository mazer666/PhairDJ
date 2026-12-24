// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/midi.rs — what the window does with the events of the controller.
//!
//! The module turns the events of the controller into messages of the
//! studio.  Two rules hold here:
//!
//!   * a continuous control only drives the studio when the soft
//!     takeover lets it: the hardware has to reach the value of the
//!     software first, so that a fader of the controller does not jump
//!     the volume of a deck;
//!   * a change of the software arms the takeover again, so that the
//!     hardware has to follow the new value of the parameter.

use iced::Task;
use phairdj_midi::MidiEvent;

use crate::app::{AppState, Message};
use crate::dj::DjState;
use crate::midi::controls::MidiTarget;
use crate::midi::{self, MidiCommand, MidiUpdate};

/// Answer a command of the MIDI hub.
pub fn handle_command(state: &mut AppState, command: MidiCommand) -> Task<Message> {
    state.midi.send(command);
    Task::none()
}

/// Answer what the MIDI worker reports.
pub fn handle_update(state: &mut AppState, update: MidiUpdate) -> Task<Message> {
    match update {
        MidiUpdate::Devices(devices) => {
            state.midi.set_devices(devices);
            Task::none()
        }
        MidiUpdate::Connected(device) => {
            state.midi.set_connected(device);
            Task::none()
        }
        MidiUpdate::Disconnected => {
            state.midi.set_disconnected();
            Task::none()
        }
        MidiUpdate::ParseError(message) => {
            state.midi.set_error(message);
            Task::none()
        }
        MidiUpdate::Failed(message) => {
            state.midi.set_error(message);
            Task::none()
        }
        MidiUpdate::Event(event) => dispatch(state, event),
    }
}

/// Let the controller drive the studio.
fn dispatch(state: &mut AppState, event: MidiEvent) -> Task<Message> {
    let Some(target) = state.midi.control_map().target_for(&event) else {
        // A control that is not bound drives nothing.
        return Task::none();
    };

    let hardware = event.normalized_value();

    if target.is_continuous() {
        let software = software_value(&state.dj, &target);

        // The hardware has to reach the value of the software before it
        // drives the parameter; otherwise the fader of the controller
        // would jump the volume of the deck.
        if !state
            .midi
            .takeover()
            .accepts(target, hardware, target.hardware_value(software))
        {
            return Task::none();
        }
    }

    let Some(message) = midi::dj_message_for(&target, target.software_value(hardware)) else {
        return Task::none();
    };

    // The message of the controller goes straight to the studio: it
    // must not arm the takeover again, the hardware is already at the
    // value of the software.
    crate::dj::update(&mut state.dj, message).map(Message::Dj)
}

/// The value the software shows for a target.
fn software_value(studio: &DjState, target: &MidiTarget) -> f32 {
    match target {
        MidiTarget::Fader { deck } => studio.deck(*deck as u32).fader,
        MidiTarget::Trim { deck } => studio.deck(*deck as u32).trim,
        MidiTarget::Eq { deck, band } => studio.deck(*deck as u32).eq_gain(*band as u32),
        MidiTarget::Filter { deck } => studio.deck(*deck as u32).filter,
        MidiTarget::Crossfader => studio.mixer().crossfader,
        MidiTarget::MasterGain => studio.mixer().master_gain,
        MidiTarget::CueMix => studio.mixer().cue_mix,
        MidiTarget::CueGain => studio.mixer().cue_gain,
        // A trigger carries no value.
        _ => 0.0,
    }
}
