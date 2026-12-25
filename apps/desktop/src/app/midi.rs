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

use crate::app::{quick_library, shortcuts};
use crate::app::{AppState, Message};
use crate::dj::DjState;
use crate::midi::controls::{MidiTarget, WindowAction};
use crate::midi::profile::ControllerPreset;
use crate::midi::{self, MidiCommand, MidiUpdate};

/// An action of the mapping of the controller.
///
/// The actions come from the table of the settings panel: the learn of
/// a target, the removal of a binding, the choice of a preset and the
/// profile of the user.
#[derive(Debug, Clone)]
pub enum MidiMappingAction {
    /// The learn of a target was started, or cancelled by a second
    /// click on the armed target.
    LearnToggled(MidiTarget),
    /// The binding of a target was removed.
    BindingCleared(MidiTarget),
    /// A built-in controller preset was chosen.
    PresetSelected(ControllerPreset),
    /// The bindings that are shipped with the application were restored.
    ResetDefaults,
    /// The controller profile was written to the file of the user.
    SaveProfile,
    /// The controller profile was written.
    ProfileSaved(Result<(), String>),
}

/// Answer a command of the MIDI hub.
pub fn handle_command(state: &mut AppState, command: MidiCommand) -> Task<Message> {
    state.midi.send(command);
    Task::none()
}

/// Answer an action of the mapping of the controller.
pub fn handle_mapping(state: &mut AppState, action: MidiMappingAction) -> Task<Message> {
    match action {
        MidiMappingAction::LearnToggled(target) => {
            state.midi.toggle_learn(target);
            Task::none()
        }
        MidiMappingAction::BindingCleared(target) => {
            state.midi.unbind_target(target);
            Task::none()
        }
        MidiMappingAction::PresetSelected(preset) => {
            state.midi.apply_preset(preset);
            Task::none()
        }
        MidiMappingAction::ResetDefaults => {
            state.midi.reset_defaults();
            Task::none()
        }
        MidiMappingAction::SaveProfile => {
            let outcome = state.midi.save_profile();
            Task::perform(async move { outcome }, |outcome| {
                Message::MidiMapping(Box::new(MidiMappingAction::ProfileSaved(outcome)))
            })
        }
        MidiMappingAction::ProfileSaved(Ok(())) => {
            state.last_error = None;
            Task::none()
        }
        MidiMappingAction::ProfileSaved(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
    }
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
    // While a target learns, the messages of the controller belong to
    // the learn: they are captured and do not drive the studio.
    if state.midi.is_learning() {
        if let Some((target, binding)) = state.midi.learn_from_message(&event) {
            state.midi.set_notice(format!(
                "{} is now driven by {}.",
                target.label(),
                binding.label()
            ));
        }
        return Task::none();
    }

    let Some(target) = state.midi.control_map().target_for(&event) else {
        // A control that is not bound drives nothing.
        return Task::none();
    };

    let hardware = event.normalized_value();

    // The actions of the window change the window itself and not the
    // studio: the quick library of the library panel and the reference
    // of the keyboard shortcuts.
    if let Some(action) = target.window_action() {
        return apply_window_action(state, action);
    }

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

    let Some(message) = midi::dj_message_for(&state.dj, &target, target.software_value(hardware))
    else {
        return Task::none();
    };

    // The message of the controller goes straight to the studio: it
    // must not arm the takeover again, the hardware is already at the
    // value of the software.
    crate::dj::update(&mut state.dj, message).map(Message::Dj)
}

/// Let the controller change the window.
///
/// The actions of the window belong to the window and not to the
/// studio: the quick library of the library panel is a state of the
/// user and is written into the settings file, the reference of the
/// keyboard shortcuts is a panel of the window.
fn apply_window_action(state: &mut AppState, action: WindowAction) -> Task<Message> {
    match action {
        WindowAction::QuickLibraryExpandToggle => {
            let expanded = !state.quick_library_expanded;
            state.quick_library_expanded = expanded;

            quick_library::persist_quick_library_expanded(state, expanded)
        }
        WindowAction::ShortcutsToggle => {
            shortcuts::toggle(state);
            Task::none()
        }
    }
}

/// The value the software shows for a target.
fn software_value(studio: &DjState, target: &MidiTarget) -> f32 {
    match target {
        MidiTarget::Fader { deck } => studio.deck(*deck as u32).fader,
        MidiTarget::Trim { deck } => studio.deck(*deck as u32).trim,
        MidiTarget::Eq { deck, band } => studio.deck(*deck as u32).eq_gain(*band as u32),
        MidiTarget::Filter { deck } => studio.deck(*deck as u32).filter,
        MidiTarget::FilterResonance { deck } => studio.deck(*deck as u32).filter_resonance,
        MidiTarget::FxMix { deck } => studio.deck(*deck as u32).fx_mix,
        MidiTarget::FxFlangerWet { deck } => studio.deck(*deck as u32).flanger_wet,
        MidiTarget::FxPhaserWet { deck } => studio.deck(*deck as u32).phaser_wet,
        MidiTarget::FxFlangerRate { deck } => studio.deck(*deck as u32).flanger_rate_hz,
        MidiTarget::FxFlangerDepth { deck } => studio.deck(*deck as u32).flanger_depth,
        MidiTarget::FxFlangerFeedback { deck } => studio.deck(*deck as u32).flanger_feedback,
        MidiTarget::FxPhaserRate { deck } => studio.deck(*deck as u32).phaser_rate_hz,
        MidiTarget::FxPhaserDepth { deck } => studio.deck(*deck as u32).phaser_depth,
        MidiTarget::FxPhaserFeedback { deck } => studio.deck(*deck as u32).phaser_feedback,
        MidiTarget::FxEchoFeedback { deck } => studio.deck(*deck as u32).echo_feedback,
        MidiTarget::FxReverbDecay { deck } => studio.deck(*deck as u32).reverb_decay,
        MidiTarget::Crossfader => studio.mixer().crossfader,
        MidiTarget::MasterGain => studio.mixer().master_gain,
        MidiTarget::CueMix => studio.mixer().cue_mix,
        MidiTarget::CueGain => studio.mixer().cue_gain,
        // The jog bend carries the position of the platter of the
        // controller; the studio shows it as the bend of the deck,
        // counted from the position the controller sent.
        MidiTarget::JogBend { deck } => studio
            .platter()
            .normalized_from_jog_bend(studio.deck(*deck as u32).jog_bend),
        // A trigger carries no value.
        _ => 0.0,
    }
}

// ---------------------------------------------------------------------------
// The state of the takeover
// ---------------------------------------------------------------------------

/// A control of the controller that waits for its takeover.
///
/// The control is ignored by the software until the hardware reaches
/// the value the software shows (MIDI-007).
#[derive(Debug, Clone, PartialEq)]
pub struct PendingTakeover {
    /// The name of the control in the interface.
    pub label: String,
    /// The value of the software in percent.
    pub percent: f32,
}

/// The controls that wait for their takeover.
///
/// The list is empty when every control of the controller has reached
/// the value of the software again.  The interface shows the list, so
/// that the user knows which control has to be moved (MIDI-007
/// criterion 3).
pub fn pending_takeovers(state: &AppState) -> Vec<PendingTakeover> {
    state
        .midi
        .takeover_state()
        .pending_targets()
        .into_iter()
        .map(|target| {
            let software = software_value(&state.dj, &target);
            PendingTakeover {
                label: target.label(),
                percent: target.hardware_value(software) * 100.0,
            }
        })
        .collect()
}
