// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/controls.rs — what a MIDI control drives.
//!
//! The module holds the behaviour of the targets:
//!
//!   * the label of a target in the user interface;
//!   * the kind of the binding a target expects;
//!   * the range of the software value a target drives;
//!   * the list of every target the studio offers.
//!
//! The tables themselves — the targets and the groups of the interface
//! — live in [`target`](super::target); they are re-exported here,
//! because the callers that know the controls and the takeover
//! together look for them here.
//!
//! The soft takeover that keeps a hardware fader from fighting with a
//! software fader lives in [`takeover`](super::takeover); it is
//! re-exported here as well.
//!
//! Nothing here knows the engine or the interface: the module speaks
//! about targets and values, so that it can be tested on its own.

use super::binding::BindingKind;
use super::target::{deck_label, eq_band_label};

pub use super::beat_roll::{beat_roll_beats, beat_roll_size_label, BEAT_ROLL_QUARTER_BEATS};

pub use super::control_map::MidiControlMap;
pub use super::takeover::{SoftTakeover, TAKEOVER_TOLERANCE};
pub use super::target::{MidiTarget, TargetGroup, WindowAction};

/// The number of the band of the equaliser: 0 = low, 1 = mid, 2 = high.
pub const EQ_BAND_COUNT: usize = 3;

/// The size of the loop the loop target of a deck places.
pub const LOOP_TOGGLE_BEATS: u32 = 4;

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
            MidiTarget::CueSplitToggle => "Cue split".to_string(),
            MidiTarget::SamplerPad { slot } => format!("Sampler pad {}", *slot as usize + 1),
            MidiTarget::FocusDeckToggle => "Focus deck".to_string(),
            MidiTarget::JogBend { deck } => format!("Jog bend {}", deck_label(*deck)),
            MidiTarget::VinylBrake { deck } => format!("Vinyl brake {}", deck_label(*deck)),
            MidiTarget::CloneDeck { deck } => format!("Clone {}", deck_label(*deck)),
            MidiTarget::QuickLibraryExpandToggle => "Quick library expand".to_string(),
            MidiTarget::ShortcutsToggle => "Shortcuts reference".to_string(),
        }
    }

    /// The action of the window the target drives.
    ///
    /// The window actions change the window itself and not the studio:
    /// the quick library of the library panel and the reference of the
    /// keyboard shortcuts.  A target that drives the studio has no
    /// window action.
    pub fn window_action(&self) -> Option<WindowAction> {
        match self {
            MidiTarget::QuickLibraryExpandToggle => Some(WindowAction::QuickLibraryExpandToggle),
            MidiTarget::ShortcutsToggle => Some(WindowAction::ShortcutsToggle),
            _ => None,
        }
    }

    /// True when the target accepts a binding of the given kind.
    ///
    /// A continuous control is moved by a continuous control change, a
    /// button is pressed by a note.  The window actions are the
    /// exception: they are buttons of the studio that a controller may
    /// send as a key or as a button of a continuous control, so both
    /// kinds fit them.
    pub fn accepts_binding_kind(&self, kind: BindingKind) -> bool {
        if self.window_action().is_some() {
            return true;
        }

        kind == self.expected_binding()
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
            MidiTarget::CloneDeck { deck } => Some(*deck),
            MidiTarget::Crossfader
            | MidiTarget::CrossfaderCurveCycle
            | MidiTarget::MasterGain
            | MidiTarget::CueMix
            | MidiTarget::CueGain
            | MidiTarget::CueSplitToggle
            | MidiTarget::SamplerPad { .. }
            | MidiTarget::FocusDeckToggle
            | MidiTarget::QuickLibraryExpandToggle
            | MidiTarget::ShortcutsToggle => None,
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
            | MidiTarget::CueSplitToggle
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
            MidiTarget::QuickLibraryExpandToggle | MidiTarget::ShortcutsToggle => {
                TargetGroup::Window
            }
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
        targets.push(MidiTarget::CueSplitToggle);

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
            // The instant double belongs to the deck the track is taken
            // from: the button of the controller clones that deck onto
            // the other one.
            targets.push(MidiTarget::CloneDeck { deck });
        }

        for slot in 0..crate::dj::SAMPLER_SLOT_COUNT {
            targets.push(MidiTarget::SamplerPad { slot: slot as u8 });
        }

        // The focus belongs to the whole studio, not to a deck: it
        // moves to the other deck.
        targets.push(MidiTarget::FocusDeckToggle);

        // The actions of the window: the quick library of the library
        // panel and the reference of the keyboard shortcuts.
        targets.push(MidiTarget::QuickLibraryExpandToggle);
        targets.push(MidiTarget::ShortcutsToggle);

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
