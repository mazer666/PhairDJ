// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/map.rs — the mapping of the controller and the MIDI learn.
//!
//! The module holds the two things that belong together:
//!
//!   * [`MidiMap`], the bindings of the controller together with the
//!     state of the MIDI learn;
//!   * the rules that keep the map clean: a control drives one target,
//!     a target is driven by one control.
//!
//! The rules of the takeover live in the hub: a map knows nothing about
//! the audio path, it only says what a control of the hardware does.

use phairdj_midi::MidiEvent;

use super::binding::MidiBinding;
use super::controls::{MidiControlMap, MidiTarget};

/// The state of the MIDI learn.
///
/// The learn waits for the message of the controller that the user
/// wants to use for a target.  While the learn is armed, the messages
/// of the controller are captured and do not drive the studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiLearnState {
    /// The learn is not waiting for a message.
    Idle,
    /// The learn waits for the message of the controller.
    Armed(MidiTarget),
}

impl MidiLearnState {
    /// The target the learn waits for.
    pub fn armed_target(&self) -> Option<MidiTarget> {
        match self {
            MidiLearnState::Idle => None,
            MidiLearnState::Armed(target) => Some(*target),
        }
    }

    /// True while the learn waits for a message.
    pub fn is_armed(&self) -> bool {
        matches!(self, MidiLearnState::Armed(_))
    }
}

/// The bindings of the controller and the state of the MIDI learn.
#[derive(Debug, Clone)]
pub struct MidiMap {
    /// The bindings of the controller.
    controls: MidiControlMap,
    /// The state of the learn.
    learn: MidiLearnState,
    /// The message the interface shows about the last attempt to learn.
    notice: Option<String>,
}

impl MidiMap {
    /// The map that is shipped with the application.
    pub fn shipped_defaults() -> Self {
        Self {
            controls: MidiControlMap::shipped_defaults(),
            learn: MidiLearnState::Idle,
            notice: None,
        }
    }

    /// The bindings of the controller.
    pub fn controls(&self) -> &MidiControlMap {
        &self.controls
    }

    /// The target the learn waits for.
    pub fn armed_target(&self) -> Option<MidiTarget> {
        self.learn.armed_target()
    }

    /// True while the learn waits for a message of the controller.
    pub fn is_learning(&self) -> bool {
        self.learn.is_armed()
    }

    /// Arm the learn for a target.
    ///
    /// The messages of the controller are captured from now on: the
    /// next one that fits the target becomes its binding.
    pub fn arm_learn(&mut self, target: MidiTarget) {
        self.learn = MidiLearnState::Armed(target);
        self.notice = None;
    }

    /// Cancel the learn.
    ///
    /// The bindings of the controller stay as they are.
    pub fn cancel_learn(&mut self) {
        self.learn = MidiLearnState::Idle;
        self.notice = None;
    }

    /// Learn a target from a message of the controller.
    ///
    /// The message must fit the target: a continuous control is learned
    /// from a control change, a button from a note.  A message of the
    /// wrong kind is ignored and reported, the learn stays armed.
    ///
    /// The learned binding replaces the binding the target had before;
    /// the control of the target is unique.
    pub fn learn_from_message(&mut self, event: &MidiEvent) -> Option<(MidiTarget, MidiBinding)> {
        let target = self.armed_target()?;
        let binding = MidiBinding::from_event(event)?;

        let expected = target.expected_binding();
        if !target.accepts_binding_kind(binding.kind()) {
            self.notice = Some(format!(
                "{} needs {}. The {} was ignored; the target is still learning.",
                target.label(),
                expected.label(),
                binding.kind().label()
            ));
            return None;
        }

        self.notice = None;
        self.learn = MidiLearnState::Idle;
        self.bind(binding, target);

        Some((target, binding))
    }

    /// Bind a control of the controller to a target.
    ///
    /// The conflicting bindings are replaced: the control drives the
    /// target now, the target it drove before is free again and the
    /// target keeps exactly one control.
    pub fn bind(&mut self, binding: MidiBinding, target: MidiTarget) {
        self.controls.bind(binding, target);
    }

    /// Remove the binding of a target.
    ///
    /// The target is not driven by the controller any more.
    pub fn unbind_target(&mut self, target: MidiTarget) -> Option<MidiBinding> {
        self.controls.unbind_target(target)
    }

    /// Restore the bindings that are shipped with the application.
    pub fn reset_to_default(&mut self) {
        self.controls.reset_to_default();
        self.learn = MidiLearnState::Idle;
        self.notice = None;
    }

    /// Replace the bindings of the controller.
    ///
    /// A built-in preset and the profile of the user both take this
    /// way into the map.
    pub fn set_controls(&mut self, controls: MidiControlMap) {
        self.controls = controls;
        self.learn = MidiLearnState::Idle;
        self.notice = None;
    }

    /// The message about the last attempt to learn.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Set the message about the last attempt to learn.
    pub fn set_notice(&mut self, message: String) {
        self.notice = Some(message);
    }
}

// ---------------------------------------------------------------------------
// The rules of the map
// ---------------------------------------------------------------------------

impl MidiControlMap {
    /// The binding that drives a target.
    ///
    /// A target has at most one binding; the map keeps that rule.
    pub fn binding_for(&self, target: MidiTarget) -> Option<MidiBinding> {
        for ((channel, note), bound) in self.notes.iter() {
            if *bound == target {
                return Some(MidiBinding::Note {
                    channel: *channel,
                    note: *note,
                });
            }
        }

        for ((channel, cc), bound) in self.controls.iter() {
            if *bound == target {
                return Some(MidiBinding::ControlChange {
                    channel: *channel,
                    cc: *cc,
                });
            }
        }

        None
    }

    /// Bind a control of the controller to a target.
    ///
    /// The conflicting bindings are replaced cleanly: the control that
    /// is bound now drives the target, the target that the control drove
    /// before loses it, and the target keeps exactly one control.
    pub fn bind(&mut self, binding: MidiBinding, target: MidiTarget) {
        // The control may drive another target already: that target
        // loses the control.
        if let Some(previous) = self.target_of(&binding) {
            if previous != target {
                self.remove_target(previous);
            }
        }

        // The target may have another control already: it is replaced,
        // so that a target never has two controls.
        if let Some(previous) = self.binding_for(target) {
            if previous != binding {
                self.remove(&previous);
            }
        }

        self.insert(binding, target);
    }

    /// Remove the binding of a target.
    ///
    /// The target is not driven by the controller any more; the binding
    /// that was removed is returned.
    pub fn unbind_target(&mut self, target: MidiTarget) -> Option<MidiBinding> {
        let binding = self.binding_for(target)?;
        self.remove(&binding);
        Some(binding)
    }

    /// Restore the bindings that are shipped with the application.
    pub fn reset_to_default(&mut self) {
        *self = Self::shipped_defaults();
    }

    /// Every binding of the map, target first.
    pub fn assignments(&self) -> Vec<(MidiTarget, MidiBinding)> {
        let mut assignments: Vec<(MidiTarget, MidiBinding)> = Vec::new();

        for ((channel, note), target) in self.notes.iter() {
            assignments.push((
                *target,
                MidiBinding::Note {
                    channel: *channel,
                    note: *note,
                },
            ));
        }

        for ((channel, cc), target) in self.controls.iter() {
            assignments.push((
                *target,
                MidiBinding::ControlChange {
                    channel: *channel,
                    cc: *cc,
                },
            ));
        }

        assignments.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));
        assignments
    }

    /// Build a map from a list of bindings.
    ///
    /// A binding that is listed twice drives the target that comes last;
    /// a target that is listed twice keeps the binding that comes last.
    pub fn from_assignments(
        assignments: impl IntoIterator<Item = (MidiTarget, MidiBinding)>,
    ) -> Self {
        let mut map = Self::default();

        for (target, binding) in assignments {
            map.bind(binding, target);
        }

        map
    }

    /// Remove every binding of a target.
    fn remove_target(&mut self, target: MidiTarget) {
        if let Some(binding) = self.binding_for(target) {
            self.remove(&binding);
        }
    }
}
