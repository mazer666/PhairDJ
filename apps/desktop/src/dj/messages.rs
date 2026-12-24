// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/messages.rs — the messages of the studio and the commands it sends.
//!
//! A message is what the interface tells the studio; a command is what
//! the studio tells the engine.  The two are kept apart so that the
//! tests can read what left the interface for the engine.

use std::path::PathBuf;

use phairdj_audio::WaveformPeaks;
use phairdj_core::TrackId;
use phairdj_stems::StemPaths;

use crate::analysis::TempoOutcome;

use super::lyrics::LyricsOutcome;
use super::{EchoDivision, LoadedTrack, MixerMode};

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
    /// The playback speed of a deck was changed.
    SetTempoRatio {
        /// The deck whose speed changed.
        deck: u32,
        /// The new speed, 0.5 … 2.0.
        ratio: f32,
    },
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
}

/// Everything the studio can be told.
#[derive(Debug, Clone)]
pub enum DjMessage {
    /// A track is loaded onto a deck.
    LoadTrack {
        /// The deck the track is loaded onto.
        deck: u32,
        /// The track.
        track: LoadedTrack,
    },
    /// The waveform of a deck was computed.
    WaveformReady {
        /// The deck the waveform belongs to.
        deck: u32,
        /// The peaks, when the analysis succeeded.
        peaks: Option<WaveformPeaks>,
    },
    /// The offline analysis of a track finished.
    ///
    /// The deck is only filled when it still holds the analysed track:
    /// an analysis that finishes after another track was loaded changes
    /// nothing.
    AnalysisReady {
        /// The deck the analysis was started for.
        deck: u32,
        /// The track that was analysed.
        track_id: TrackId,
        /// The file that was analysed.
        path: PathBuf,
        /// The tempo of the track, when the analysis succeeded.
        result: TempoOutcome,
        /// The musical key of the track, when the engine found one.
        ///
        /// The key is written onto the deck that still holds the track
        /// and into the library, so that the badge of the Camelot wheel
        /// and the harmonic filter know it.
        key: Option<String>,
    },
    /// The lyrics of a track were resolved.
    ///
    /// The deck is only filled when it still holds that track: a
    /// resolution that finishes after another track was loaded changes
    /// nothing (LYR-001).
    LyricsReady {
        /// The deck the resolution was started for.
        deck: u32,
        /// The track the lyrics belong to.
        ///
        /// The value is the identifier the lyrics are stored under: the
        /// identifier of the library, or the one that was derived from the
        /// content of the file.
        track_id: TrackId,
        /// The file the lyrics were resolved for.
        ///
        /// A track of the library is named by its identifier; a track that
        /// was dropped onto a deck is named by the file it lies in, so the
        /// deck can tell whether it still holds it.
        path: PathBuf,
        /// The result of the resolution.
        result: LyricsOutcome,
    },
    /// The tempo of a deck was halved.
    ///
    /// The value is stored as a manual beatgrid override and wins over
    /// the detected tempo (BPM-003).
    HalveBpm {
        /// The deck.
        deck: u32,
    },
    /// The tempo of a deck was doubled.
    ///
    /// The value is stored as a manual beatgrid override and wins over
    /// the detected tempo (BPM-003).
    DoubleBpm {
        /// The deck.
        deck: u32,
    },
    /// The beatgrid of a deck was nudged.
    ///
    /// The nudge moves the first beat of the grid by a number of
    /// milliseconds: a positive delta moves the grid later, a negative
    /// delta moves it earlier.  The shift is stored as a manual
    /// beatgrid override (BPM-003).
    NudgeBeatgrid {
        /// The deck, named by its place in the studio.
        deck: usize,
        /// The step in milliseconds.
        delta_ms: f32,
    },
    /// The tempo of a deck was tapped.
    ///
    /// The tempo is read out of the gaps between the taps of the user.
    TapBpm(usize),
    /// The play button of a deck was pressed.
    TogglePlay {
        /// The deck.
        deck: u32,
    },
    /// A deck was moved to another position.
    Seek {
        /// The deck.
        deck: u32,
        /// The new position in frames.
        frame: u64,
    },
    /// The playback speed of a deck was set.
    SetTempo {
        /// The deck.
        deck: u32,
        /// The new speed, 0.5 … 2.0.
        ratio: f32,
    },
    /// The playback speed of a deck was nudged.
    NudgeTempo {
        /// The deck.
        deck: u32,
        /// The step, negative for slower.
        delta: f32,
    },
    /// The range of the tempo fader of a deck was switched.
    ///
    /// The message switches to the next range of the cycle: ±4 %,
    /// ±8 %, ±16 % and ±50 %.
    CyclePitchRange {
        /// The deck.
        deck: u32,
    },
    /// The channel fader of a deck was set.
    SetFader {
        /// The deck.
        deck: u32,
        /// The new position, 0.0 … 1.0.
        value: f32,
    },
    /// A band of the equaliser of a deck was set.
    SetEq {
        /// The deck.
        deck: u32,
        /// The band: 0 = low, 1 = mid, 2 = high.
        band: u32,
        /// The new linear gain.
        gain: f32,
    },
    /// A band of the equaliser of a deck was killed or released.
    ToggleEqKill {
        /// The deck.
        deck: u32,
        /// The band: 0 = low, 1 = mid, 2 = high.
        band: u32,
    },
    /// The filter of a deck was set.
    SetFilter {
        /// The deck.
        deck: u32,
        /// The new bipolar value, −1.0 … 1.0.
        value: f32,
    },
    /// The cue point of a deck was stored at the playhead.
    SetCue {
        /// The deck.
        deck: u32,
    },
    /// The deck jumped to its cue point.
    JumpToCue {
        /// The deck.
        deck: u32,
    },
    /// The four beat loop of a deck was switched on or off.
    ToggleLoop {
        /// The deck.
        deck: u32,
    },
    /// A hot cue pad was pressed.
    ///
    /// An empty pad stores a cue point at the playhead; a pad that holds
    /// a cue point jumps to it.
    HotCuePad {
        /// The deck.
        deck: u32,
        /// The pad: 0 … 3.
        slot: u32,
    },
    /// The cue point of a hot cue pad was removed.
    ClearHotCue {
        /// The deck.
        deck: u32,
        /// The pad: 0 … 3.
        slot: u32,
    },
    /// The size of the auto loop was chosen.
    ///
    /// Choosing the size the loop already runs in switches the loop off.
    SetLoopBeats {
        /// The deck.
        deck: u32,
        /// The new size of the loop in beats: 1, 2, 4 or 8.
        beats: u32,
    },
    /// The gain of a separated stem was set.
    SetStemGain {
        /// The deck.
        deck: u32,
        /// The stem: 0 = vocals, 1 = drums, 2 = bass, 3 = other.
        stem: u32,
        /// The new linear gain, 0.0 … 1.5.
        gain: f32,
    },
    /// A separated stem was muted or released.
    ToggleStemMute {
        /// The deck.
        deck: u32,
        /// The stem: 0 = vocals, 1 = drums, 2 = bass, 3 = other.
        stem: u32,
    },
    /// The mixer strip of a deck was switched.
    SetMixerMode {
        /// The deck.
        deck: u32,
        /// What the strip shows from now on.
        mode: MixerMode,
    },
    /// The user asked for the stems of the track on a deck.
    ///
    /// The separation runs in the background; the deck stays playable
    /// while it runs.
    SeparateStems(usize),
    /// The separation of a track finished.
    ///
    /// The deck is only filled when it still holds that track: a
    /// separation that finishes after another track was loaded changes
    /// nothing.
    StemsReady {
        /// The deck the separation was started for.
        deck: u32,
        /// The track the stems belong to.
        track_id: TrackId,
        /// The file the stems were separated from.
        path: PathBuf,
        /// The stems, when the separation succeeded.
        ///
        /// The reason is in the error branch when it failed: the studio
        /// shows it on the deck instead of pretending the stems exist.
        result: Result<StemPaths, String>,
    },
    /// The crossfader was moved.
    SetCrossfader {
        /// The new position, 0.0 = deck A, 1.0 = deck B.
        value: f32,
    },
    /// The master gain was set.
    SetMasterGain {
        /// The new gain, 0.0 … 1.0.
        value: f32,
    },
    /// The panic mute was engaged or released.
    TogglePanicMute,
    /// The cue source of a deck was switched.
    ///
    /// The deck is named by its place in the studio: 0 = deck A,
    /// 1 = deck B.  A cued deck is heard in the headphones before its
    /// channel fader (AUDIO-009).
    ToggleDeckCue(usize),
    /// The key lock of a deck was switched.
    ///
    /// With the key lock engaged the tempo fader of the deck changes the
    /// tempo without changing the musical key of the track (DECK-006).
    ToggleKeyLock(usize),
    /// The blend of the cue bus was set.
    ///
    /// The value mixes what the headphones carry between the cued decks
    /// and the master output: 0.0 = cue only, 1.0 = master only.
    SetCueMix(f32),
    /// The gain of the cue bus was set.
    ///
    /// The value scales the cue bus: 0.0 = muted, 1.0 = unity.
    SetCueGain(f32),
    /// The wet mix of the stereo echo of a deck was set.
    SetFxEchoWet {
        /// The deck.
        deck: u32,
        /// The new wet mix, 0.0 … 1.0.
        value: f32,
    },
    /// The feedback of the stereo echo of a deck was set.
    SetFxEchoFeedback {
        /// The deck.
        deck: u32,
        /// The new feedback, 0.0 … 0.9.
        value: f32,
    },
    /// The stereo echo of a deck was locked to a beat division.
    SetFxEchoDivision {
        /// The deck.
        deck: u32,
        /// The division the echo is locked to.
        division: EchoDivision,
    },
    /// The wet mix of the stereo reverb of a deck was set.
    SetFxReverbWet {
        /// The deck.
        deck: u32,
        /// The new wet mix, 0.0 … 1.0.
        value: f32,
    },
    /// The decay of the stereo reverb of a deck was set.
    SetFxReverbDecay {
        /// The deck.
        deck: u32,
        /// The new decay, 0.0 … 0.95.
        value: f32,
    },
    /// The effects of a deck were cleared.
    ClearDeckFx {
        /// The deck.
        deck: u32,
    },
    /// The effect panel of a deck was opened or closed.
    ToggleFxPanel {
        /// The deck.
        deck: u32,
    },
    /// A deck was synchronised to the other deck.
    ///
    /// The deck is named by its place in the studio: 0 = deck A,
    /// 1 = deck B.
    SyncDeck(usize),
    /// A deck was moved by a whole number of beats.
    ///
    /// The jump uses the beatgrid of the deck, so the deck lands on a
    /// beat of the grid (DECK-002, BPM-007).  The deck is named by its
    /// place in the studio: 0 = deck A, 1 = deck B.  The number of
    /// beats is one of −4, −1, 1 and 4.
    BeatJump {
        /// The deck.
        deck: usize,
        /// The number of beats, negative for backwards.
        beats: i32,
    },
    /// The playback speed of a deck was put back to 1.00x.
    ResetTempo(usize),
    /// The filter of a deck was put back to the bypass position.
    ResetFilter(usize),
    /// The equaliser of a deck was put back to unity.
    ResetDeckEq(usize),
    /// The crossfader was put back to the centre.
    ResetCrossfader,
    /// The recording of a transition macro was started.
    ///
    /// From now on every control change of the user is written into
    /// the event list of the macro (MACRO-001).
    StartMacroRecord,
    /// The recording of a transition macro was stopped.
    ///
    /// The macro is written into the store of the macros (MACRO-002).
    StopMacroRecord,
    /// The name of the macro that is recorded was changed.
    ///
    /// The name the user typed is the name of the macro that is saved;
    /// without a name the macro keeps the name of the studio.
    MacroNameChanged(String),
    /// The replay of a macro of the store was started.
    ///
    /// The message carries the identifier of the macro.
    StartMacroReplay(String),
    /// The replay of the running macro was stopped.
    StopMacroReplay,
    /// A macro of the store was removed.
    ///
    /// The message carries the identifier of the macro.
    DeleteMacro(String),
    /// The clock of the interface ticked.
    Tick,
}
