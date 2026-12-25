// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/target.rs — the controls of the studio a MIDI message can drive.
//!
//! The module holds the two tables that name the controls:
//!
//!   * [`MidiTarget`], the control of the studio a MIDI message can
//!     drive;
//!   * [`TargetGroup`], the group a target belongs to in the interface.
//!
//! The behaviour of a target — its label, its range, the kind of the
//! binding it expects — lives in [`controls`](super::controls), which
//! re-exports the types of this module.  The tables live here, so that
//! the file that answers "what does this target do" stays readable.
//!
//! Nothing here knows the engine or the interface: the module speaks
//! about targets and their groups, so that it can be tested on its own.

use serde::{Deserialize, Serialize};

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
    /// The split of the cue bus of the mixer.
    ///
    /// The target engages the split and releases it again: while the
    /// split runs the left channel of the headphones carries the cue bus
    /// and the right channel carries the master bus.
    CueSplitToggle,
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
    /// The instant double of a deck.
    ///
    /// The target puts the track of the deck onto the other one: the same
    /// file, the same tempo, the same key lock and the same place in the
    /// track.  The other deck must be stopped: a deck that plays is
    /// replaced only after the user confirmed it a second time.
    CloneDeck {
        /// The deck the track is taken from: 0 = deck A, 1 = deck B.
        deck: usize,
    },
    /// The quick library of the studio was expanded or compacted.
    ///
    /// The target belongs to the window and not to the studio: it opens
    /// the quick library of the library panel and closes it again.  The
    /// state is a setting of the user, so that the next start of the
    /// application shows the quick library the way the DJ left it.
    QuickLibraryExpandToggle,
    /// The reference of the keyboard shortcuts was opened or closed.
    ///
    /// The target belongs to the window and not to the studio: it shows
    /// the list of the keyboard shortcuts and hides it again.
    ShortcutsToggle,
}

/// An action of the window that a MIDI message can drive.
///
/// The actions of the window are the ones that change the window
/// itself and not the studio: the state of the panel and the state of
/// the quick library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WindowAction {
    /// The quick library of the studio was expanded or compacted.
    QuickLibraryExpandToggle,
    /// The reference of the keyboard shortcuts was opened or closed.
    ShortcutsToggle,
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
    /// The actions of the window: the quick library and the reference
    /// of the keyboard shortcuts.
    Window,
}

impl TargetGroup {
    /// The groups in the order the interface shows them.
    pub fn all() -> [TargetGroup; 6] {
        [
            TargetGroup::Mixer,
            TargetGroup::DeckA,
            TargetGroup::DeckB,
            TargetGroup::CuesAndFx,
            TargetGroup::Sampler,
            TargetGroup::Window,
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
            TargetGroup::Window => "Window",
        }
    }
}

/// The name of a deck in the user interface.
pub(crate) fn deck_label(deck: usize) -> &'static str {
    match deck {
        0 => "A",
        1 => "B",
        _ => "?",
    }
}

/// The name of a band of the equaliser in the user interface.
pub(crate) fn eq_band_label(band: usize) -> &'static str {
    match band {
        0 => "low",
        1 => "mid",
        2 => "high",
        _ => "?",
    }
}
