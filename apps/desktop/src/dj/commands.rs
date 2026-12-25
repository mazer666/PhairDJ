// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/commands.rs — the commands the studio sends to the engine.
//!
//! A command names every call that left the interface for the engine,
//! with the value it carried.  The list of the commands is the trace of
//! a session: the tests read it to prove what the interface asked for.

use std::path::PathBuf;

/// A command the interface dispatched to the engine.
///
/// The list is the trace of the session: it names every call that left
/// the interface, with the value it carried.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineCommand {
    /// A track was loaded onto a deck.
    Load {
        /// The deck the track was loaded onto.
        deck: u32,
        /// The file that was loaded.
        path: PathBuf,
    },
    /// A deck was started.
    Play {
        /// The deck that was started.
        deck: u32,
    },
    /// A deck was stopped.
    Pause {
        /// The deck that was stopped.
        deck: u32,
    },
    /// A deck was moved to another position.
    Seek {
        /// The deck that was moved.
        deck: u32,
        /// The new position in frames.
        frame: u64,
    },
    /// The channel fader of a deck was changed.
    SetFader {
        /// The deck whose fader changed.
        deck: u32,
        /// The new fader position, 0.0 … 1.0.
        value: f32,
    },
    /// The channel trim of a deck was changed.
    SetTrim {
        /// The deck whose trim changed.
        deck: u32,
        /// The new linear gain, 0.25 … 2.0.
        value: f32,
    },
    /// A band of the equaliser was changed.
    SetEq {
        /// The deck whose equaliser changed.
        deck: u32,
        /// The band: 0 = low, 1 = mid, 2 = high.
        band: u32,
        /// The new linear gain.
        gain: f32,
    },
    /// A band of the equaliser was killed or released.
    SetEqKill {
        /// The deck whose equaliser changed.
        deck: u32,
        /// The band: 0 = low, 1 = mid, 2 = high.
        band: u32,
        /// True when the band is muted.
        kill: bool,
    },
    /// The filter of a deck was changed.
    SetFilter {
        /// The deck whose filter changed.
        deck: u32,
        /// The new bipolar filter value, −1.0 … 1.0.
        value: f32,
    },
    /// The resonance of the filter of a deck was changed.
    SetFilterResonance {
        /// The deck whose filter changed.
        deck: u32,
        /// The new resonance (Q), 0.5 … 10.0.
        resonance: f32,
    },
    /// The playback speed of a deck was changed.
    SetTempoRatio {
        /// The deck whose speed changed.
        deck: u32,
        /// The new speed, 0.5 … 2.0.
        ratio: f32,
    },
    /// The jog bend of a deck was changed.
    ///
    /// The bend sits next to the tempo ratio and does not touch it: the
    /// tempo slider of the user keeps its value while the platter is
    /// bent.
    SetJogBend {
        /// The deck whose bend changed.
        deck: u32,
        /// The new bend, 0.5 … 1.5.
        bend_ratio: f32,
    },
    /// The vinyl brake of a deck was started.
    VinylBrake {
        /// The deck that was braked.
        deck: u32,
        /// The length of the ramp in milliseconds.
        duration_ms: u32,
    },
    /// A preview of a track was started on the cue bus.
    StartPreview {
        /// The file that is previewed.
        path: PathBuf,
    },
    /// The preview of a track was stopped.
    StopPreview,
    /// A cue point was stored.
    SetCue {
        /// The deck the cue point belongs to.
        deck: u32,
        /// The slot the cue point was written to.
        slot: u32,
        /// The position of the cue point in frames.
        frame: u64,
    },
    /// A cue point was played.
    JumpToCue {
        /// The deck the cue point belongs to.
        deck: u32,
        /// The slot the cue point was read from.
        slot: u32,
    },
    /// A cue point was removed.
    ClearCue {
        /// The deck the cue point belongs to.
        deck: u32,
        /// The slot the cue point was removed from.
        slot: u32,
    },
    /// The gain of a separated stem was changed.
    SetStemGain {
        /// The deck the stem belongs to.
        deck: u32,
        /// The stem: 0 = vocals, 1 = drums, 2 = bass, 3 = other.
        stem: u32,
        /// The new linear gain.
        gain: f32,
    },
    /// The separated stems of a track were loaded onto a deck.
    LoadStems {
        /// The deck the stems were loaded onto.
        deck: u32,
        /// The file the stems were separated from.
        path: PathBuf,
    },
    /// The loop region of a deck was changed.
    SetLoop {
        /// The deck the loop belongs to.
        deck: u32,
        /// The first frame of the loop.
        start: u64,
        /// The frame behind the loop.
        end: u64,
        /// True when the loop is active.
        enabled: bool,
    },
    /// The loop region of a deck was removed.
    ClearLoop {
        /// The deck the loop belonged to.
        deck: u32,
    },
    /// The crossfader was moved.
    SetCrossfader {
        /// The new position, 0.0 = deck A, 1.0 = deck B.
        value: f32,
    },
    /// The curve of the crossfader was changed.
    SetCrossfaderCurve {
        /// The code of the curve: 0 = constant power, 1 = linear,
        /// 2 = scratch cut.
        curve: u8,
    },
    /// The master gain was changed.
    SetMasterGain {
        /// The new gain, 0.0 … 1.0.
        value: f32,
    },
    /// The panic mute was engaged or released.
    SetPanicMute {
        /// True when the master output is muted.
        muted: bool,
    },
    /// The cue source of a deck was selected or released.
    SetDeckCue {
        /// The deck whose cue source changed.
        deck: u32,
        /// True when the deck feeds the cue bus.
        enabled: bool,
    },
    /// The blend of the cue bus was changed.
    SetCueMix {
        /// The new blend, 0.0 = cue only, 1.0 = master only.
        value: f32,
    },
    /// The gain of the cue bus was changed.
    SetCueGain {
        /// The new gain, 0.0 … 1.5.
        value: f32,
    },
    /// The cue bus was split or released.
    SetCueSplit {
        /// True when the cue bus is split: the left channel of the
        /// headphones carries the cue bus and the right channel carries
        /// the master bus.
        enabled: bool,
    },
    /// The stereo echo of a deck was changed.
    SetFxEcho {
        /// The deck whose echo changed.
        deck: u32,
        /// The share of the echo that is added to the dry signal.
        wet: f32,
        /// The feedback of the delay line.
        feedback: f32,
        /// The delay time of the echo in milliseconds.
        delay_ms: f32,
    },
    /// The stereo reverb of a deck was changed.
    SetFxReverb {
        /// The deck whose reverb changed.
        deck: u32,
        /// The share of the reverb that is added to the dry signal.
        wet: f32,
        /// The decay of the room.
        decay: f32,
    },
    /// The stereo flanger of a deck was changed.
    SetFxFlanger {
        /// The deck whose flanger changed.
        deck: u32,
        /// The share of the flanger that is added to the dry signal.
        wet: f32,
        /// The rate of the modulation LFO in hertz.
        rate_hz: f32,
        /// The depth of the modulation.
        depth: f32,
        /// The feedback of the delay line.
        feedback: f32,
    },
    /// The stereo phaser of a deck was changed.
    SetFxPhaser {
        /// The deck whose phaser changed.
        deck: u32,
        /// The share of the phaser that is added to the dry signal.
        wet: f32,
        /// The rate of the modulation LFO in hertz.
        rate_hz: f32,
        /// The depth of the modulation.
        depth: f32,
        /// The feedback of the cascade.
        feedback: f32,
    },
    /// The effects of a deck were cleared.
    ClearFx {
        /// The deck whose effects were cleared.
        deck: u32,
    },
    /// The key lock of a deck was engaged or released.
    ///
    /// With the key lock engaged the deck changes its tempo without
    /// changing the musical key of the track (DECK-006).
    SetKeyLock {
        /// The deck whose key lock changed.
        deck: u32,
        /// True when the key lock is engaged.
        enabled: bool,
    },
    /// The slip mode of a deck was engaged or released.
    ///
    /// While the slip mode is engaged the deck keeps a hidden playhead
    /// that advances with the material.
    SetSlip {
        /// The deck whose slip mode changed.
        deck: u32,
        /// True when the slip mode is engaged.
        enabled: bool,
    },
    /// The audio streams were opened again.
    ///
    /// The record names the configuration the streams were opened with.
    ReopenAudio {
        /// The sample rate the streams were opened with.
        sample_rate: u32,
        /// The buffer size the streams were opened with.
        buffer_size: u32,
        /// The output device the settings named.
        output_device: Option<String>,
        /// The cue device the settings named.
        cue_device: Option<String>,
    },
    /// A sample was loaded into a pad of the performance sampler.
    LoadSample {
        /// The pad the sample was loaded into.
        slot: u8,
        /// The file that was loaded.
        path: PathBuf,
    },
    /// A pad of the performance sampler was triggered.
    TriggerSample {
        /// The pad that was triggered.
        slot: u8,
    },
    /// A pad of the performance sampler was stopped.
    StopSample {
        /// The pad that was stopped.
        slot: u8,
    },
    /// The gain of a pad of the performance sampler was changed.
    SetSampleGain {
        /// The pad the gain belongs to.
        slot: u8,
        /// The new linear gain.
        gain: f32,
    },
    /// The loop of a pad of the performance sampler was changed.
    SetSampleLoop {
        /// The pad the loop belongs to.
        slot: u8,
        /// True when the sample repeats.
        enabled: bool,
    },
}
