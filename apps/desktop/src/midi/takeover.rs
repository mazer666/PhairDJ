// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/takeover.rs — the soft takeover of the continuous controls.
//!
//! A hardware fader that is moved while the software fader stands
//! somewhere else would jump the volume of the deck.  The takeover
//! therefore ignores the hardware until its value reaches the value of
//! the software (MIDI-007).
//!
//! The state is kept per target, not per control of the controller: a
//! rebound fader keeps the rule that the hardware has to follow the
//! software first.

use std::collections::BTreeMap;

use super::controls::MidiTarget;

/// The width of the band in which a hardware control is taken to have
/// reached the value of the software.
///
/// The value is a part of the range of the control: 0.02 is about two
/// and a half steps of the 127 steps of a MIDI controller.  It belongs
/// into the settings file as soon as the settings know a MIDI section;
/// until then it lives here, named and documented.
pub const TAKEOVER_TOLERANCE: f32 = 0.02;

/// The state of the takeover of one continuous control.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverState {
    /// The hardware control drives the parameter.
    Engaged,
    /// The hardware control is ignored until it reaches the value of
    /// the software.
    Pending {
        /// The last value of the hardware, when the hardware was moved
        /// already.
        last_hardware: Option<f32>,
    },
}

/// The soft takeover of the continuous controls (MIDI-007).
///
/// A hardware fader that is moved while the software fader stands
/// somewhere else would jump the volume of the deck.  The takeover
/// therefore ignores the hardware until its value reaches the value of
/// the software: the hardware has to cross the software value, or come
/// so close to it that the difference is inside the tolerance.
#[derive(Debug, Clone)]
pub struct SoftTakeover {
    /// The band in which the hardware has reached the software value.
    tolerance: f32,
    /// The state of every control that was seen.
    states: BTreeMap<MidiTarget, TakeoverState>,
}

impl SoftTakeover {
    /// A takeover with the given tolerance.
    pub fn new(tolerance: f32) -> Self {
        Self {
            tolerance,
            states: BTreeMap::new(),
        }
    }

    /// The tolerance of the takeover.
    #[allow(dead_code)]
    pub fn tolerance(&self) -> f32 {
        self.tolerance
    }

    /// Arm the takeover of a control.
    ///
    /// The software moved the parameter: the hardware is ignored again
    /// until it reaches the new value of the software.
    pub fn arm(&mut self, target: MidiTarget) {
        self.states.insert(
            target,
            TakeoverState::Pending {
                last_hardware: None,
            },
        );
    }

    /// Forget the state of a control.
    ///
    /// The control starts from scratch: the next value of the hardware
    /// waits for the value of the software again.  A control that was
    /// rebound or removed uses this.
    pub fn forget(&mut self, target: MidiTarget) {
        self.states.remove(&target);
    }

    /// Forget the state of every control.
    ///
    /// The whole map of the controller was replaced: every control
    /// starts from the value of the software again.
    pub fn clear(&mut self) {
        self.states.clear();
    }

    /// The state of the takeover of a control.
    ///
    /// A control that was never seen waits for its first value.
    pub fn state(&self, target: &MidiTarget) -> TakeoverState {
        self.states
            .get(target)
            .copied()
            .unwrap_or(TakeoverState::Pending {
                last_hardware: None,
            })
    }

    /// True while the hardware is ignored for the control.
    pub fn is_pending(&self, target: &MidiTarget) -> bool {
        !matches!(self.state(target), TakeoverState::Engaged)
    }

    /// The controls that wait for their takeover.
    ///
    /// The list is what the interface shows: a control of the list is
    /// ignored until the hardware reaches the value of the software.
    pub fn pending_targets(&self) -> Vec<MidiTarget> {
        self.states
            .keys()
            .filter(|target| self.is_pending(target))
            .copied()
            .collect()
    }

    /// Decide whether the hardware may drive the control.
    ///
    /// The hardware value and the software value are both from zero to
    /// one.  The hardware may drive the control when its value has
    /// reached the value of the software inside the tolerance, or when it
    /// has crossed it.
    pub fn accepts(&mut self, target: MidiTarget, hardware: f32, software: f32) -> bool {
        match self.state(&target) {
            TakeoverState::Engaged => true,
            TakeoverState::Pending { last_hardware } => {
                if (hardware - software).abs() <= self.tolerance {
                    self.states.insert(target, TakeoverState::Engaged);
                    return true;
                }

                if let Some(last) = last_hardware {
                    if crossed(last, hardware, software) {
                        self.states.insert(target, TakeoverState::Engaged);
                        return true;
                    }
                }

                self.states.insert(
                    target,
                    TakeoverState::Pending {
                        last_hardware: Some(hardware),
                    },
                );
                false
            }
        }
    }
}

/// True when the hardware moved from one side of the software value to
/// the other.
fn crossed(last: f32, hardware: f32, software: f32) -> bool {
    (last - software) * (hardware - software) < 0.0
}
