// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/control_map.rs — the binding of the MIDI controls to the targets.
//!
//! The map keeps the notes and the continuous controls apart: a note
//! carries an action, a control carries a value.  The targets themselves
//! live in [`controls`](super::controls).
//!
//! Nothing here knows the engine or the interface: the module speaks
//! about bindings and targets, so that it can be tested on its own.

use std::collections::BTreeMap;

use phairdj_midi::MidiEvent;

use super::binding::MidiBinding;
use super::controls::MidiTarget;

/// The binding of the MIDI controls of a controller to the targets.
///
/// The map keeps the notes and the continuous controls apart: a note
/// carries an action, a control carries a value.
#[derive(Debug, Clone, Default)]
pub struct MidiControlMap {
    /// The bindings of the keys: channel and key number.
    pub(super) notes: BTreeMap<(u8, u8), MidiTarget>,
    /// The bindings of the continuous controls: channel and number.
    pub(super) controls: BTreeMap<(u8, u8), MidiTarget>,
}

impl MidiControlMap {
    /// The bindings that are shipped with the application.
    ///
    /// The keys are the pads a controller of the common layout has on
    /// its first bank, the controls are the faders and the knobs of the
    /// same bank.  A user replaces them with MIDI learn.
    pub fn shipped_defaults() -> Self {
        let mut map = Self::default();

        // The keys of the first bank: transport, cue and sync.
        for (note, target) in [
            (36, MidiTarget::TogglePlay { deck: 0 }),
            (37, MidiTarget::TogglePlay { deck: 1 }),
            (38, MidiTarget::JumpToCue { deck: 0 }),
            (39, MidiTarget::JumpToCue { deck: 1 }),
            (40, MidiTarget::SyncDeck { deck: 0 }),
            (41, MidiTarget::SyncDeck { deck: 1 }),
            (42, MidiTarget::PflCue { deck: 0 }),
            (43, MidiTarget::PflCue { deck: 1 }),
            (44, MidiTarget::KeyLock { deck: 0 }),
            (45, MidiTarget::KeyLock { deck: 1 }),
        ] {
            map.notes.insert((1, note), target);
        }

        // The continuous controls of the first bank.
        for (cc, target) in [
            (1, MidiTarget::Fader { deck: 0 }),
            (2, MidiTarget::Fader { deck: 1 }),
            (3, MidiTarget::Crossfader),
            (4, MidiTarget::MasterGain),
            (5, MidiTarget::Filter { deck: 0 }),
            (6, MidiTarget::Filter { deck: 1 }),
            (7, MidiTarget::Eq { deck: 0, band: 0 }),
            (8, MidiTarget::Eq { deck: 0, band: 1 }),
            (9, MidiTarget::Eq { deck: 0, band: 2 }),
            (10, MidiTarget::Eq { deck: 1, band: 0 }),
            (11, MidiTarget::Eq { deck: 1, band: 1 }),
            (12, MidiTarget::Eq { deck: 1, band: 2 }),
            (13, MidiTarget::CueMix),
            (14, MidiTarget::CueGain),
            (15, MidiTarget::Trim { deck: 0 }),
            (16, MidiTarget::Trim { deck: 1 }),
        ] {
            map.controls.insert((1, cc), target);
        }

        map
    }

    /// The target a MIDI event drives, when the event is bound.
    pub fn target_for(&self, event: &MidiEvent) -> Option<MidiTarget> {
        match event {
            MidiEvent::NoteOn { channel, note, .. } => self.notes.get(&(*channel, *note)).copied(),
            MidiEvent::ControlChange { channel, cc, .. } => {
                self.controls.get(&(*channel, *cc)).copied()
            }
            // A key that is released carries no action: the action
            // belongs to the press.
            MidiEvent::NoteOff { .. } => None,
        }
    }

    /// The bindings of the map, one line each, for the settings view.
    pub fn bindings(&self) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();

        for ((channel, note), target) in self.notes.iter() {
            lines.push(format!("Ch {channel} key {note} → {}", target.label()));
        }

        for ((channel, cc), target) in self.controls.iter() {
            lines.push(format!("Ch {channel} CC {cc} → {}", target.label()));
        }

        lines
    }

    /// The target a MIDI control drives, when the control is bound.
    pub(super) fn target_of(&self, binding: &MidiBinding) -> Option<MidiTarget> {
        match binding {
            MidiBinding::Note { channel, note } => self.notes.get(&(*channel, *note)).copied(),
            MidiBinding::ControlChange { channel, cc } => {
                self.controls.get(&(*channel, *cc)).copied()
            }
        }
    }

    /// Insert a binding into the map without touching the other ones.
    pub(super) fn insert(&mut self, binding: MidiBinding, target: MidiTarget) {
        match binding {
            MidiBinding::Note { channel, note } => {
                self.notes.insert((channel, note), target);
            }
            MidiBinding::ControlChange { channel, cc } => {
                self.controls.insert((channel, cc), target);
            }
        }
    }

    /// Remove a binding from the map.
    pub(super) fn remove(&mut self, binding: &MidiBinding) {
        match binding {
            MidiBinding::Note { channel, note } => {
                self.notes.remove(&(*channel, *note));
            }
            MidiBinding::ControlChange { channel, cc } => {
                self.controls.remove(&(*channel, *cc));
            }
        }
    }
}
