// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/controls.rs — what a MIDI control drives and how it takes over.
//!
//! The module holds three things:
//!
//!   * [`MidiTarget`], the control of the studio a MIDI message can
//!     drive;
//!   * [`MidiControlMap`], the binding of the MIDI controls of a
//!     controller to those targets;
//!   * [`SoftTakeover`], the state machine that keeps a hardware fader
//!     and a software fader from fighting each other (MIDI-007).
//!
//! Nothing here knows the engine or the interface: the module speaks
//! about targets and values, so that it can be tested on its own.

use std::collections::BTreeMap;

use phairdj_midi::MidiEvent;

/// The width of the band in which a hardware control is taken to have
/// reached the value of the software.
///
/// The value is a part of the range of the control: 0.02 is about two
/// and a half steps of the 127 steps of a MIDI controller.  It belongs
/// into the settings file as soon as the settings know a MIDI section;
/// until then it lives here, named and documented.
pub const TAKEOVER_TOLERANCE: f32 = 0.02;

/// The number of the band of the equaliser: 0 = low, 1 = mid, 2 = high.
pub const EQ_BAND_COUNT: usize = 3;

/// A control of the studio that a MIDI message can drive.
///
/// A target is either a trigger — the message starts an action — or a
/// continuous control, whose value the message carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiTarget {
    /// The transport of a deck.
    TogglePlay {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The cue point of a deck.
    JumpToCue {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The sync of a deck.
    SyncDeck {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The channel fader of a deck.
    Fader {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// A band of the equaliser of a deck.
    Eq {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
        /// The band: 0 = low, 1 = mid, 2 = high.
        band: usize,
    },
    /// The channel trim of a deck.
    ///
    /// The trim is the gain in front of the fader; the value is a
    /// linear gain, 1.0 = 0 dB.
    Trim {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The filter of a deck.
    Filter {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The cue source of a deck.
    ///
    /// The target switches the deck into the headphones: a cued deck is
    /// heard before its channel fader (AUDIO-009).
    PflCue {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The key lock of a deck.
    ///
    /// The target engages or releases the key lock (master tempo): with
    /// the lock engaged the tempo fader changes the tempo of the track
    /// without changing its musical key (DECK-006).
    KeyLock {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The crossfader of the mixer.
    Crossfader,
    /// The master gain of the mixer.
    MasterGain,
    /// The blend of the cue bus of the mixer.
    CueMix,
    /// The gain of the cue bus of the mixer.
    CueGain,
}

impl MidiTarget {
    /// The label of the target in the user interface.
    pub fn label(&self) -> String {
        match self {
            MidiTarget::TogglePlay { deck } => format!("Play/Pause {}", deck_label(*deck)),
            MidiTarget::JumpToCue { deck } => format!("Cue jump {}", deck_label(*deck)),
            MidiTarget::SyncDeck { deck } => format!("Sync {}", deck_label(*deck)),
            MidiTarget::Fader { deck } => format!("Fader {}", deck_label(*deck)),
            MidiTarget::Eq { deck, band } => {
                format!("EQ {} {}", eq_band_label(*band), deck_label(*deck))
            }
            MidiTarget::Trim { deck } => format!("Trim {}", deck_label(*deck)),
            MidiTarget::Filter { deck } => format!("Filter {}", deck_label(*deck)),
            MidiTarget::PflCue { deck } => format!("PFL cue {}", deck_label(*deck)),
            MidiTarget::KeyLock { deck } => format!("Key lock {}", deck_label(*deck)),
            MidiTarget::Crossfader => "Crossfader".to_string(),
            MidiTarget::MasterGain => "Master gain".to_string(),
            MidiTarget::CueMix => "Cue mix".to_string(),
            MidiTarget::CueGain => "Cue gain".to_string(),
        }
    }

    /// True when the target carries a value that the hardware moves
    /// continuously.
    ///
    /// Only such a target needs the soft takeover; a trigger has no
    /// position that could fight with the software.
    pub fn is_continuous(&self) -> bool {
        matches!(
            self,
            MidiTarget::Fader { .. }
                | MidiTarget::Trim { .. }
                | MidiTarget::Eq { .. }
                | MidiTarget::Filter { .. }
                | MidiTarget::Crossfader
                | MidiTarget::MasterGain
                | MidiTarget::CueMix
                | MidiTarget::CueGain
        )
    }

    /// The range of the software value the target drives.
    ///
    /// The range is the one of the engine: a fader runs from zero to
    /// one, a filter from minus one to one and a band of the equaliser
    /// from zero to two.
    pub fn software_range(&self) -> (f32, f32) {
        match self {
            MidiTarget::Fader { .. } | MidiTarget::Crossfader | MidiTarget::MasterGain => {
                (0.0, 1.0)
            }
            MidiTarget::Eq { .. } => (0.0, 2.0),
            MidiTarget::Trim { .. } => (crate::dj::MIN_TRIM, crate::dj::MAX_TRIM),
            MidiTarget::Filter { .. } => (-1.0, 1.0),
            MidiTarget::CueMix => (0.0, 1.0),
            MidiTarget::CueGain => (0.0, crate::dj::MAX_CUE_GAIN),
            _ => (0.0, 1.0),
        }
    }

    /// The value of the target for a hardware value from zero to one.
    pub fn software_value(&self, hardware: f32) -> f32 {
        let (minimum, maximum) = self.software_range();
        minimum + hardware.clamp(0.0, 1.0) * (maximum - minimum)
    }

    /// The hardware value from zero to one for a software value.
    pub fn hardware_value(&self, software: f32) -> f32 {
        let (minimum, maximum) = self.software_range();
        ((software - minimum) / (maximum - minimum)).clamp(0.0, 1.0)
    }
}

impl std::fmt::Display for MidiTarget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.label())
    }
}

/// The name of a deck in the user interface.
fn deck_label(deck: usize) -> &'static str {
    match deck {
        0 => "A",
        1 => "B",
        _ => "?",
    }
}

/// The name of a band of the equaliser in the user interface.
fn eq_band_label(band: usize) -> &'static str {
    match band {
        0 => "low",
        1 => "mid",
        2 => "high",
        _ => "?",
    }
}

/// The binding of the MIDI controls of a controller to the targets.
///
/// The map keeps the notes and the continuous controls apart: a note
/// carries an action, a control carries a value.
#[derive(Debug, Clone, Default)]
pub struct MidiControlMap {
    /// The bindings of the keys: channel and key number.
    notes: BTreeMap<(u8, u8), MidiTarget>,
    /// The bindings of the continuous controls: channel and number.
    controls: BTreeMap<(u8, u8), MidiTarget>,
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

    /// Bind a MIDI control to a target.
    ///
    /// An existing binding of the same control is replaced.
    #[allow(dead_code)]
    pub fn bind(&mut self, event: &MidiEvent, target: MidiTarget) {
        match event {
            MidiEvent::NoteOn { channel, note, .. } => {
                self.notes.insert((*channel, *note), target);
            }
            MidiEvent::ControlChange { channel, cc, .. } => {
                self.controls.insert((*channel, *cc), target);
            }
            MidiEvent::NoteOff { .. } => {}
        }
    }

    /// Remove the binding of a MIDI control.
    ///
    /// The control is no longer driven by MIDI afterwards.
    #[allow(dead_code)]
    pub fn unbind(&mut self, event: &MidiEvent) -> bool {
        match event {
            MidiEvent::NoteOn { channel, note, .. } => {
                self.notes.remove(&(*channel, *note)).is_some()
            }
            MidiEvent::ControlChange { channel, cc, .. } => {
                self.controls.remove(&(*channel, *cc)).is_some()
            }
            MidiEvent::NoteOff { .. } => false,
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
}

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
    #[allow(dead_code)]
    pub fn is_pending(&self, target: &MidiTarget) -> bool {
        !matches!(self.state(target), TakeoverState::Engaged)
    }

    /// The controls that wait for their takeover.
    #[allow(dead_code)]
    pub fn pending_targets(&self) -> Vec<MidiTarget> {
        self.states
            .iter()
            .filter(|(_, state)| !matches!(state, TakeoverState::Engaged))
            .map(|(target, _)| *target)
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
