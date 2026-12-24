// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/binding.rs — the control of a controller that drives a target.
//!
//! A binding names the control of the hardware: a key of a pad or a
//! continuous control.  The binding is the counterpart of a
//! [`MidiTarget`](super::controls::MidiTarget): the target names what
//! the studio does, the binding names the control of the controller
//! that does it.
//!
//! The binding is the part of the mapping that is written into the
//! controller profile of the user, so it is serialised in a stable
//! shape.

use phairdj_midi::MidiEvent;
use serde::{Deserialize, Serialize};

/// The kind of a binding.
///
/// The kind tells a button apart from a knob: a button is pressed with
/// a note, a knob is moved with a continuous control change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingKind {
    /// A key of a pad: it is pressed and released.
    Note,
    /// A continuous control: a knob, a fader or a wheel.
    ControlChange,
}

impl BindingKind {
    /// The name of the kind in the user interface.
    pub fn label(&self) -> &'static str {
        match self {
            BindingKind::Note => "a key",
            BindingKind::ControlChange => "a continuous control (CC)",
        }
    }
}

/// The control of a controller that drives a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MidiBinding {
    /// A key of a pad.
    Note {
        /// The channel of the key: 1 … 16.
        channel: u8,
        /// The number of the key: 0 … 127.
        note: u8,
    },
    /// A continuous control.
    ControlChange {
        /// The channel of the control: 1 … 16.
        channel: u8,
        /// The number of the control: 0 … 127.
        cc: u8,
    },
}

impl MidiBinding {
    /// The binding a MIDI event offers.
    ///
    /// A released key carries no binding: the action belongs to the
    /// press, not to the release.
    pub fn from_event(event: &MidiEvent) -> Option<Self> {
        match event {
            MidiEvent::NoteOn { channel, note, .. } => Some(MidiBinding::Note {
                channel: *channel,
                note: *note,
            }),
            MidiEvent::ControlChange { channel, cc, .. } => Some(MidiBinding::ControlChange {
                channel: *channel,
                cc: *cc,
            }),
            MidiEvent::NoteOff { .. } => None,
        }
    }

    /// The kind of the binding.
    pub fn kind(&self) -> BindingKind {
        match self {
            MidiBinding::Note { .. } => BindingKind::Note,
            MidiBinding::ControlChange { .. } => BindingKind::ControlChange,
        }
    }

    /// The text of the binding in the user interface.
    ///
    /// The text names the channel and the control, so that the user can
    /// find the knob on the controller: `Ch 1 · CC 15`.
    pub fn label(&self) -> String {
        match self {
            MidiBinding::Note { channel, note } => format!("Ch {channel} · Note {note}"),
            MidiBinding::ControlChange { channel, cc } => format!("Ch {channel} · CC {cc}"),
        }
    }
}

impl std::fmt::Display for MidiBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.label())
    }
}
