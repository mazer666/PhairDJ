// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/controls.rs — what a MIDI control drives.
//!
//! The module holds two things:
//!
//!   * [`MidiTarget`], the control of the studio a MIDI message can
//!     drive;
//!   * [`MidiControlMap`], the binding of the MIDI controls of a
//!     controller to those targets.
//!
//! The soft takeover that keeps a hardware fader from fighting with a
//! software fader lives in [`takeover`](super::takeover); it is
//! re-exported here for the callers that know the controls and the
//! takeover together.
//!
//! Nothing here knows the engine or the interface: the module speaks
//! about targets and values, so that it can be tested on its own.

use std::collections::BTreeMap;

use phairdj_midi::MidiEvent;
use serde::{Deserialize, Serialize};

use super::binding::{BindingKind, MidiBinding};

pub use super::beat_roll::{beat_roll_beats, beat_roll_size_label, BEAT_ROLL_QUARTER_BEATS};

pub use super::takeover::{SoftTakeover, TAKEOVER_TOLERANCE};

/// The number of the band of the equaliser: 0 = low, 1 = mid, 2 = high.
pub const EQ_BAND_COUNT: usize = 3;

/// The size of the loop the loop target of a deck places.
pub const LOOP_TOGGLE_BEATS: u32 = 4;

/// A control of the studio that a MIDI message can drive.
///
/// A target is either a trigger — the message starts an action — or a
/// continuous control, whose value the message carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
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
    /// A hot cue pad of a deck.
    ///
    /// The pad behaves the way the hot cue buttons of the studio
    /// behave: an empty pad stores the playhead as its cue point, a
    /// pad that holds a cue point jumps back to it.
    HotCue {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
        /// The pad: 0 = hot cue 1 … 7 = hot cue 8.
        slot: usize,
    },
    /// A beat jump of a deck.
    ///
    /// The jump uses the beatgrid of the deck, so the deck lands on a
    /// beat of the grid (DECK-002).
    BeatJump {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
        /// The number of beats, negative for backwards.
        beats: i32,
    },
    /// The four beat loop of a deck.
    ///
    /// The target places the four beat loop at the playhead and takes
    /// it away again when it is pressed a second time.
    LoopToggle4 {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The slip mode of a deck.
    ///
    /// The target engages the slip mode of the deck and releases it
    /// again: while the mode runs the deck keeps a hidden playhead that
    /// advances with the material.
    SlipToggle {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// A beat-roll pad of a deck.
    ///
    /// The target runs a loop of a fraction of a beat on the deck; the
    /// pad that runs ends the beat-roll when it is pressed again.
    BeatRoll {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
        /// The size of the roll in quarter beats.
        ///
        /// The size is counted in quarter beats, so that the size is a
        /// whole number: 1 = a quarter beat, 2 = a half beat, 4 = a beat
        /// and 8 = two beats.
        quarter_beats: u8,
    },
    /// The wet/dry mix of the effect rack of a deck.
    ///
    /// The mix scales the wet share of both effects of the deck: at
    /// zero the deck is dry, at one the effects are as wet as their own
    /// wet mix says.  The target is a continuous control, so it needs
    /// the soft takeover (MIDI-007).
    FxMix {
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
    /// A pad of the performance sampler.
    ///
    /// The target plays the sample of the pad from the beginning.  A pad
    /// that chokes takes the sample away from the other pads of the
    /// choke group before it sounds.
    SamplerPad {
        /// The pad: 0 = pad 1 … 3 = pad 4.
        slot: u8,
    },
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
            MidiTarget::HotCue { deck, slot } => {
                format!("Hot cue {} {}", slot + 1, deck_label(*deck))
            }
            MidiTarget::BeatJump { deck, beats } => {
                format!("Beat jump {beats:+} {}", deck_label(*deck))
            }
            MidiTarget::LoopToggle4 { deck } => format!("Loop 4-beat {}", deck_label(*deck)),
            MidiTarget::SlipToggle { deck } => format!("Slip {}", deck_label(*deck)),
            MidiTarget::BeatRoll {
                deck,
                quarter_beats,
            } => format!(
                "Beat roll {} {}",
                beat_roll_size_label(*quarter_beats),
                deck_label(*deck)
            ),
            MidiTarget::FxMix { deck } => format!("FX mix {}", deck_label(*deck)),
            MidiTarget::Crossfader => "Crossfader".to_string(),
            MidiTarget::MasterGain => "Master gain".to_string(),
            MidiTarget::CueMix => "Cue mix".to_string(),
            MidiTarget::CueGain => "Cue gain".to_string(),
            MidiTarget::SamplerPad { slot } => format!("Sampler pad {}", *slot as usize + 1),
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
                | MidiTarget::FxMix { .. }
                | MidiTarget::Crossfader
                | MidiTarget::MasterGain
                | MidiTarget::CueMix
                | MidiTarget::CueGain
        )
    }

    /// The kind of binding the target expects.
    ///
    /// A continuous control is moved by a continuous control change, a
    /// button is pressed by a note.  The MIDI learn uses the kind to
    /// tell the user that a message of the wrong kind was ignored.
    pub fn expected_binding(&self) -> BindingKind {
        if self.is_continuous() {
            BindingKind::ControlChange
        } else {
            BindingKind::Note
        }
    }

    /// The deck the target belongs to, when it belongs to one.
    pub fn deck(&self) -> Option<usize> {
        match self {
            MidiTarget::TogglePlay { deck }
            | MidiTarget::JumpToCue { deck }
            | MidiTarget::SyncDeck { deck }
            | MidiTarget::Fader { deck }
            | MidiTarget::Eq { deck, .. }
            | MidiTarget::Trim { deck }
            | MidiTarget::Filter { deck }
            | MidiTarget::PflCue { deck }
            | MidiTarget::KeyLock { deck }
            | MidiTarget::HotCue { deck, .. }
            | MidiTarget::BeatJump { deck, .. }
            | MidiTarget::LoopToggle4 { deck }
            | MidiTarget::SlipToggle { deck }
            | MidiTarget::BeatRoll { deck, .. }
            | MidiTarget::FxMix { deck } => Some(*deck),
            MidiTarget::Crossfader
            | MidiTarget::MasterGain
            | MidiTarget::CueMix
            | MidiTarget::CueGain
            | MidiTarget::SamplerPad { .. } => None,
        }
    }

    /// The group of the target in the interface.
    ///
    /// The groups keep the table of the mapping readable: the mixer
    /// sits apart from the two decks, the cues and the key locks form
    /// the group of the buttons of the decks.
    pub fn group(&self) -> TargetGroup {
        match self {
            MidiTarget::Crossfader
            | MidiTarget::MasterGain
            | MidiTarget::CueMix
            | MidiTarget::CueGain => TargetGroup::Mixer,
            MidiTarget::JumpToCue { .. }
            | MidiTarget::PflCue { .. }
            | MidiTarget::KeyLock { .. }
            | MidiTarget::HotCue { .. }
            | MidiTarget::BeatJump { .. }
            | MidiTarget::LoopToggle4 { .. }
            | MidiTarget::SlipToggle { .. }
            | MidiTarget::BeatRoll { .. }
            | MidiTarget::FxMix { .. } => TargetGroup::CuesAndFx,
            MidiTarget::SamplerPad { .. } => TargetGroup::Sampler,
            _ => match self.deck() {
                Some(0) => TargetGroup::DeckA,
                Some(1) => TargetGroup::DeckB,
                _ => TargetGroup::Mixer,
            },
        }
    }

    /// Every target the studio offers.
    ///
    /// The list is the complete set of the rows of the mapping table:
    /// a target without a binding is shown as well, so that the user
    /// can learn it.
    pub fn all() -> Vec<MidiTarget> {
        let mut targets: Vec<MidiTarget> = Vec::new();

        for deck in 0..crate::dj::DECK_COUNT {
            targets.push(MidiTarget::TogglePlay { deck });
            targets.push(MidiTarget::SyncDeck { deck });
            targets.push(MidiTarget::Fader { deck });
            targets.push(MidiTarget::Trim { deck });
            targets.push(MidiTarget::Filter { deck });

            for band in 0..EQ_BAND_COUNT {
                targets.push(MidiTarget::Eq { deck, band });
            }
        }

        targets.push(MidiTarget::Crossfader);
        targets.push(MidiTarget::MasterGain);
        targets.push(MidiTarget::CueMix);
        targets.push(MidiTarget::CueGain);

        for deck in 0..crate::dj::DECK_COUNT {
            targets.push(MidiTarget::JumpToCue { deck });
            targets.push(MidiTarget::PflCue { deck });
            targets.push(MidiTarget::KeyLock { deck });

            for slot in 0..crate::dj::HOT_CUE_SLOTS {
                targets.push(MidiTarget::HotCue { deck, slot });
            }

            for beats in crate::dj::BEAT_JUMP_BEATS {
                targets.push(MidiTarget::BeatJump { deck, beats });
            }

            targets.push(MidiTarget::LoopToggle4 { deck });
            targets.push(MidiTarget::SlipToggle { deck });

            for quarter_beats in BEAT_ROLL_QUARTER_BEATS {
                targets.push(MidiTarget::BeatRoll {
                    deck,
                    quarter_beats,
                });
            }

            targets.push(MidiTarget::FxMix { deck });
        }

        for slot in 0..crate::dj::SAMPLER_SLOT_COUNT {
            targets.push(MidiTarget::SamplerPad { slot: slot as u8 });
        }

        targets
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
            MidiTarget::FxMix { .. } => (0.0, 1.0),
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

/// The group a target belongs to in the interface.
///
/// The group is a part of the presentation: the target itself does not
/// know about the table of the settings panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetGroup {
    /// The controls of the mixer.
    Mixer,
    /// The controls of the first deck.
    DeckA,
    /// The controls of the second deck.
    DeckB,
    /// The buttons of the decks: the cue points, the cue source, the
    /// key lock, the hot cue pads, the beat jumps, the four beat loop
    /// and the mix of the effect rack.
    CuesAndFx,
    /// The pads of the performance sampler.
    Sampler,
}

impl TargetGroup {
    /// The groups in the order the interface shows them.
    pub fn all() -> [TargetGroup; 5] {
        [
            TargetGroup::Mixer,
            TargetGroup::DeckA,
            TargetGroup::DeckB,
            TargetGroup::CuesAndFx,
            TargetGroup::Sampler,
        ]
    }

    /// The name of the group in the user interface.
    pub fn label(&self) -> &'static str {
        match self {
            TargetGroup::Mixer => "Mixer",
            TargetGroup::DeckA => "Deck A",
            TargetGroup::DeckB => "Deck B",
            TargetGroup::CuesAndFx => "Cues & FX",
            TargetGroup::Sampler => "Sampler",
        }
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
