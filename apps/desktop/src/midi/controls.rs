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
//!     controller to those targets, which lives in
//!     [`control_map`](super::control_map) and is re-exported here.
//!
//! The soft takeover that keeps a hardware fader from fighting with a
//! software fader lives in [`takeover`](super::takeover); it is
//! re-exported here for the callers that know the controls and the
//! takeover together.
//!
//! Nothing here knows the engine or the interface: the module speaks
//! about targets and values, so that it can be tested on its own.

use serde::{Deserialize, Serialize};

use super::binding::BindingKind;

pub use super::beat_roll::{beat_roll_beats, beat_roll_size_label, BEAT_ROLL_QUARTER_BEATS};

pub use super::control_map::MidiControlMap;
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
    /// The resonance of the filter of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the resonance (Q) of the filter of the deck (MIXER-002).
    /// It needs the soft takeover, like every other knob.
    FilterResonance {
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
    /// The quantize mode of a deck.
    ///
    /// The target engages the quantize mode of the deck and releases it
    /// again: while the mode runs the hot cue points, the auto loop and
    /// the beat-rolls of the deck land on the beats of its beatgrid
    /// (DECK-003, DECK-004).
    QuantizeToggle {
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
    /// The wet mix of the flanger of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the wet mix of the flanger of the deck, so it needs the
    /// soft takeover (MIDI-007).
    FxFlangerWet {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The wet mix of the phaser of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the wet mix of the phaser of the deck, so it needs the
    /// soft takeover (MIDI-007).
    FxPhaserWet {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The slot of the effect rack of a deck.
    ///
    /// The target walks through the four effects of the rack: the echo,
    /// the reverb, the flanger and the phaser.  It is a trigger, so it
    /// needs a note and no soft takeover.
    FxSlotCycle {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The rate of the modulation of the flanger of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the rate of the low frequency oscillator that sweeps the
    /// delay line of the flanger, so it needs the soft takeover
    /// (MIDI-007).
    FxFlangerRate {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The depth of the modulation of the flanger of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the depth of the modulation of the flanger, so it needs
    /// the soft takeover (MIDI-007).
    FxFlangerDepth {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The feedback of the delay line of the flanger of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the feedback of the flanger, so it needs the soft
    /// takeover (MIDI-007).
    FxFlangerFeedback {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The rate of the modulation of the phaser of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the rate of the low frequency oscillator that sweeps the
    /// cascade of the phaser, so it needs the soft takeover (MIDI-007).
    FxPhaserRate {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The depth of the modulation of the phaser of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the depth of the modulation of the phaser, so it needs
    /// the soft takeover (MIDI-007).
    FxPhaserDepth {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The feedback of the cascade of the phaser of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the feedback of the phaser, so it needs the soft takeover
    /// (MIDI-007).
    FxPhaserFeedback {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The feedback of the echo of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the feedback of the stereo echo, so it needs the soft
    /// takeover (MIDI-007).
    FxEchoFeedback {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The decay of the reverb of a deck.
    ///
    /// The target is a continuous control: a knob of the controller
    /// moves the decay of the stereo reverb, so it needs the soft
    /// takeover (MIDI-007).
    FxReverbDecay {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The crossfader of the mixer.
    Crossfader,
    /// The cycle of the curve of the crossfader.
    ///
    /// The target walks through the curves of the mixer: the equal-power
    /// curve, then the linear blend, then the scratch cut, then the
    /// equal-power curve again.  It is a trigger, so it needs a note and
    /// no soft takeover (MIXER-003).
    CrossfaderCurveCycle,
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
    /// The focus of the studio moves to the other deck.
    ///
    /// The target is a trigger: the focus moves to the other deck when
    /// the button of the controller is pressed, so that the library and
    /// the deck agree on the deck the DJ works with.
    FocusDeckToggle,
    /// The jog bend of a deck.
    ///
    /// The target is the platter of the controller: a knob that stands
    /// from zero to one bends the deck, and the middle of the knob is
    /// the normal speed.  The range the bend reaches is a setting of
    /// the product, so the target carries the position of the knob and
    /// the studio maps it onto the range the DJ chose.
    JogBend {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The vinyl brake of a deck.
    ///
    /// The target brings the deck to a stop and pauses it.  The length
    /// of the ramp is a setting of the product, so the target carries no
    /// value: the button of the controller is a trigger.
    VinylBrake {
        /// The deck: 0 = deck A, 1 = deck B.
        deck: usize,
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
            MidiTarget::FilterResonance { deck } => {
                format!("Filter resonance {}", deck_label(*deck))
            }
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
            MidiTarget::QuantizeToggle { deck } => format!("Quantize {}", deck_label(*deck)),
            MidiTarget::BeatRoll {
                deck,
                quarter_beats,
            } => format!(
                "Beat roll {} {}",
                beat_roll_size_label(*quarter_beats),
                deck_label(*deck)
            ),
            MidiTarget::FxMix { deck } => format!("FX mix {}", deck_label(*deck)),
            MidiTarget::FxFlangerWet { deck } => {
                format!("FX flanger wet {}", deck_label(*deck))
            }
            MidiTarget::FxPhaserWet { deck } => format!("FX phaser wet {}", deck_label(*deck)),
            MidiTarget::FxSlotCycle { deck } => format!("FX slot {}", deck_label(*deck)),
            MidiTarget::FxFlangerRate { deck } => {
                format!("FX flanger rate {}", deck_label(*deck))
            }
            MidiTarget::FxFlangerDepth { deck } => {
                format!("FX flanger depth {}", deck_label(*deck))
            }
            MidiTarget::FxFlangerFeedback { deck } => {
                format!("FX flanger feedback {}", deck_label(*deck))
            }
            MidiTarget::FxPhaserRate { deck } => {
                format!("FX phaser rate {}", deck_label(*deck))
            }
            MidiTarget::FxPhaserDepth { deck } => {
                format!("FX phaser depth {}", deck_label(*deck))
            }
            MidiTarget::FxPhaserFeedback { deck } => {
                format!("FX phaser feedback {}", deck_label(*deck))
            }
            MidiTarget::FxEchoFeedback { deck } => {
                format!("FX echo feedback {}", deck_label(*deck))
            }
            MidiTarget::FxReverbDecay { deck } => {
                format!("FX reverb decay {}", deck_label(*deck))
            }
            MidiTarget::Crossfader => "Crossfader".to_string(),
            MidiTarget::CrossfaderCurveCycle => "Crossfader curve".to_string(),
            MidiTarget::MasterGain => "Master gain".to_string(),
            MidiTarget::CueMix => "Cue mix".to_string(),
            MidiTarget::CueGain => "Cue gain".to_string(),
            MidiTarget::SamplerPad { slot } => format!("Sampler pad {}", *slot as usize + 1),
            MidiTarget::FocusDeckToggle => "Focus deck".to_string(),
            MidiTarget::JogBend { deck } => format!("Jog bend {}", deck_label(*deck)),
            MidiTarget::VinylBrake { deck } => format!("Vinyl brake {}", deck_label(*deck)),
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
                | MidiTarget::FilterResonance { .. }
                | MidiTarget::FxMix { .. }
                | MidiTarget::FxFlangerWet { .. }
                | MidiTarget::FxPhaserWet { .. }
                | MidiTarget::FxFlangerRate { .. }
                | MidiTarget::FxFlangerDepth { .. }
                | MidiTarget::FxFlangerFeedback { .. }
                | MidiTarget::FxPhaserRate { .. }
                | MidiTarget::FxPhaserDepth { .. }
                | MidiTarget::FxPhaserFeedback { .. }
                | MidiTarget::FxEchoFeedback { .. }
                | MidiTarget::FxReverbDecay { .. }
                | MidiTarget::Crossfader
                | MidiTarget::MasterGain
                | MidiTarget::CueMix
                | MidiTarget::CueGain
                | MidiTarget::JogBend { .. }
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
            | MidiTarget::FilterResonance { deck }
            | MidiTarget::PflCue { deck }
            | MidiTarget::KeyLock { deck }
            | MidiTarget::HotCue { deck, .. }
            | MidiTarget::BeatJump { deck, .. }
            | MidiTarget::LoopToggle4 { deck }
            | MidiTarget::SlipToggle { deck }
            | MidiTarget::QuantizeToggle { deck }
            | MidiTarget::BeatRoll { deck, .. }
            | MidiTarget::FxMix { deck }
            | MidiTarget::FxFlangerWet { deck }
            | MidiTarget::FxPhaserWet { deck }
            | MidiTarget::FxSlotCycle { deck }
            | MidiTarget::FxFlangerRate { deck }
            | MidiTarget::FxFlangerDepth { deck }
            | MidiTarget::FxFlangerFeedback { deck }
            | MidiTarget::FxPhaserRate { deck }
            | MidiTarget::FxPhaserDepth { deck }
            | MidiTarget::FxPhaserFeedback { deck }
            | MidiTarget::FxEchoFeedback { deck }
            | MidiTarget::FxReverbDecay { deck } => Some(*deck),
            MidiTarget::JogBend { deck } | MidiTarget::VinylBrake { deck } => Some(*deck),
            MidiTarget::Crossfader
            | MidiTarget::CrossfaderCurveCycle
            | MidiTarget::MasterGain
            | MidiTarget::CueMix
            | MidiTarget::CueGain
            | MidiTarget::SamplerPad { .. }
            | MidiTarget::FocusDeckToggle => None,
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
            | MidiTarget::CrossfaderCurveCycle
            | MidiTarget::MasterGain
            | MidiTarget::CueMix
            | MidiTarget::CueGain
            | MidiTarget::FocusDeckToggle => TargetGroup::Mixer,
            MidiTarget::JumpToCue { .. }
            | MidiTarget::PflCue { .. }
            | MidiTarget::KeyLock { .. }
            | MidiTarget::HotCue { .. }
            | MidiTarget::BeatJump { .. }
            | MidiTarget::LoopToggle4 { .. }
            | MidiTarget::SlipToggle { .. }
            | MidiTarget::QuantizeToggle { .. }
            | MidiTarget::BeatRoll { .. }
            | MidiTarget::FxMix { .. }
            | MidiTarget::FxFlangerWet { .. }
            | MidiTarget::FxPhaserWet { .. }
            | MidiTarget::FxSlotCycle { .. }
            | MidiTarget::FxFlangerRate { .. }
            | MidiTarget::FxFlangerDepth { .. }
            | MidiTarget::FxFlangerFeedback { .. }
            | MidiTarget::FxPhaserRate { .. }
            | MidiTarget::FxPhaserDepth { .. }
            | MidiTarget::FxPhaserFeedback { .. }
            | MidiTarget::FxEchoFeedback { .. }
            | MidiTarget::FxReverbDecay { .. } => TargetGroup::CuesAndFx,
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
            targets.push(MidiTarget::FilterResonance { deck });

            for band in 0..EQ_BAND_COUNT {
                targets.push(MidiTarget::Eq { deck, band });
            }
        }

        targets.push(MidiTarget::Crossfader);
        targets.push(MidiTarget::CrossfaderCurveCycle);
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
            targets.push(MidiTarget::QuantizeToggle { deck });

            for quarter_beats in BEAT_ROLL_QUARTER_BEATS {
                targets.push(MidiTarget::BeatRoll {
                    deck,
                    quarter_beats,
                });
            }

            targets.push(MidiTarget::FxMix { deck });
            targets.push(MidiTarget::FxFlangerWet { deck });
            targets.push(MidiTarget::FxPhaserWet { deck });
            // The rack of the deck offers every value of its effects to
            // the controller: the slot that is in front, the modulation
            // of the flanger and of the phaser, the feedback of the
            // echo and the decay of the reverb.
            targets.push(MidiTarget::FxSlotCycle { deck });
            targets.push(MidiTarget::FxFlangerRate { deck });
            targets.push(MidiTarget::FxFlangerDepth { deck });
            targets.push(MidiTarget::FxFlangerFeedback { deck });
            targets.push(MidiTarget::FxPhaserRate { deck });
            targets.push(MidiTarget::FxPhaserDepth { deck });
            targets.push(MidiTarget::FxPhaserFeedback { deck });
            targets.push(MidiTarget::FxEchoFeedback { deck });
            targets.push(MidiTarget::FxReverbDecay { deck });
            targets.push(MidiTarget::JogBend { deck });
            targets.push(MidiTarget::VinylBrake { deck });
        }

        for slot in 0..crate::dj::SAMPLER_SLOT_COUNT {
            targets.push(MidiTarget::SamplerPad { slot: slot as u8 });
        }

        // The focus belongs to the whole studio, not to a deck: it
        // moves to the other deck.
        targets.push(MidiTarget::FocusDeckToggle);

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
            MidiTarget::FilterResonance { .. } => (
                crate::dj::MIN_FILTER_RESONANCE,
                crate::dj::MAX_FILTER_RESONANCE,
            ),
            MidiTarget::FxMix { .. }
            | MidiTarget::FxFlangerWet { .. }
            | MidiTarget::FxPhaserWet { .. } => (0.0, 1.0),
            // The rate of the modulation is a frequency: the range is
            // the one the engine accepts.
            MidiTarget::FxFlangerRate { .. } | MidiTarget::FxPhaserRate { .. } => (
                crate::dj::MODULATION_RATE_MIN_HZ,
                crate::dj::MODULATION_RATE_MAX_HZ,
            ),
            MidiTarget::FxFlangerDepth { .. } | MidiTarget::FxPhaserDepth { .. } => {
                (0.0, crate::dj::MODULATION_DEPTH_MAX)
            }
            MidiTarget::FxFlangerFeedback { .. } | MidiTarget::FxPhaserFeedback { .. } => {
                (0.0, crate::dj::MODULATION_FEEDBACK_MAX)
            }
            // The feedback of the echo and the decay of the reverb have
            // their own limits in the engine.
            MidiTarget::FxEchoFeedback { .. } => (0.0, crate::dj::ECHO_FEEDBACK_MAX),
            MidiTarget::FxReverbDecay { .. } => (0.0, crate::dj::REVERB_DECAY_MAX),
            MidiTarget::CueMix => (0.0, 1.0),
            MidiTarget::CueGain => (0.0, crate::dj::MAX_CUE_GAIN),
            // The jog bend carries the position of the platter of the
            // controller, not the bend itself: the studio maps the
            // position onto the range the DJ chose in the settings.
            MidiTarget::JogBend { .. } => (0.0, 1.0),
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
