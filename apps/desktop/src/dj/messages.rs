// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/messages.rs — the messages the studio can be told.
//!
//! A message is what the interface tells the studio; the commands the
//! studio sends to the engine live in `dj/commands.rs`.  The two are
//! kept apart so that the tests can read what left the interface for
//! the engine.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use phairdj_audio::{CrossfaderCurve, WaveformPeaks};
use phairdj_core::TrackId;
use phairdj_macros::TransitionMode;
use phairdj_stems::StemPaths;

use crate::analysis::TempoOutcome;

use super::lyrics::LyricsOutcome;
use super::sampler::SampleRequest;
use super::waveform::WaveformRequest;
use super::{EchoDivision, FxParameter, FxSlot, LoadedTrack, MixerMode};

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
    /// The waveform of a deck was measured in the background; the deck
    /// is only filled when it still holds that track.
    WaveformReady {
        /// The track the waveform was measured for.
        request: WaveformRequest,
        /// The peaks, when the file could be decoded.
        peaks: Option<WaveformPeaks>,
    },
    /// The offline analysis of a track finished; the deck is only filled
    /// when it still holds the analysed track.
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
        /// The key is written onto the deck and into the library.
        key: Option<String>,
    },
    /// The lyrics of a track were resolved; the deck is only filled when
    /// it still holds that track (LYR-001).
    LyricsReady {
        /// The deck the resolution was started for.
        deck: u32,
        /// The track the lyrics belong to.
        ///
        /// The value is the identifier the lyrics are stored under.
        track_id: TrackId,
        /// The file the lyrics were resolved for.
        ///
        /// A track of the library is named by its identifier; a dropped
        /// track by the file it lies in.
        path: PathBuf,
        /// The result of the resolution.
        result: LyricsOutcome,
    },
    /// The tempo of a deck was halved; the value wins over the detected
    /// tempo (BPM-003).
    HalveBpm {
        /// The deck.
        deck: u32,
    },
    /// The tempo of a deck was doubled; the value wins over the detected
    /// tempo (BPM-003).
    DoubleBpm {
        /// The deck.
        deck: u32,
    },
    /// The downbeat of a deck was put under the playhead (BPM-003).
    SetDownbeat(usize),
    /// The beatgrid of a deck was shifted: a positive delta moves the
    /// first beat of the grid later, a negative one earlier (BPM-003).
    ShiftBeatgrid {
        /// The deck, named by its place in the studio.
        deck: usize,
        /// The step in milliseconds.
        delta_ms: i32,
    },
    /// The tempo of a deck was tapped; the tempo is read out of the gaps
    /// between the taps of the user.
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
    /// The range of the tempo fader of a deck was switched: the message
    /// switches to the next range of the settings: ±8 %, ±16 %, ±100 %.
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
    /// The channel trim of a deck was set; the trim is the gain in front
    /// of the fader, a linear gain with 1.0 = 0 dB.
    SetTrim {
        /// The deck.
        deck: u32,
        /// The new linear gain, 0.25 … 2.0.
        value: f32,
    },
    /// The channel trim of a deck was put back to 0 dB.
    ResetDeckTrim(usize),
    /// The auto gain matched the track of a deck to the target loudness; a deck
    /// without a measured loudness keeps its trim and says why.
    AutoGainTrim(u32),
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
    /// The resonance of the filter of a deck was set.
    SetFilterResonance {
        /// The deck.
        deck: u32,
        /// The new resonance (Q), 0.5 … 10.0.
        resonance: f32,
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
    /// A hot cue pad was pressed: an empty pad stores a cue point at the
    /// playhead; a filled pad jumps to it.
    HotCuePad {
        /// The deck.
        deck: u32,
        /// The pad: 0 … 7.
        slot: u32,
    },
    /// The cue point of a hot cue pad was removed.
    ClearHotCue {
        /// The deck.
        deck: u32,
        /// The pad: 0 … 7.
        slot: u32,
    },
    /// The name of a hot cue pad was set: an empty name takes the name of the
    /// pad away again.
    SetHotCueLabel {
        /// The deck.
        deck: u32,
        /// The pad: 0 … 7.
        slot: u32,
        /// The new name of the pad.
        label: Option<String>,
    },
    /// The name of a hot cue pad is edited in the deck: the same pad a second
    /// time stops the edit.
    EditHotCueLabel {
        /// The deck.
        deck: u32,
        /// The pad: 0 … 7.
        slot: u32,
    },
    /// The text of the name that is edited changed.
    HotCueLabelChanged {
        /// The deck.
        deck: u32,
        /// The new text of the name.
        text: String,
    },
    /// The colour of a hot cue pad was switched to the next one.
    CycleHotCueColor {
        /// The deck.
        deck: u32,
        /// The pad: 0 … 7.
        slot: u32,
    },
    /// The size of the auto loop was chosen.
    /// Choosing the size the loop already runs in switches the loop off.
    SetLoopBeats {
        /// The deck.
        deck: u32,
        /// The new size of the loop in beats: 1, 2, 4 or 8.
        beats: u32,
    },
    /// The slip mode of a deck was switched on or off.
    ///
    /// While the slip mode is engaged the deck keeps a hidden playhead
    /// that advances with the material.
    ToggleSlip {
        /// The deck.
        deck: u32,
    },
    /// The quantize mode of a deck was switched on or off.
    ///
    /// While the mode is engaged the hot cue points, the auto loop and
    /// the beat-rolls of the deck land on the beats of its beatgrid.
    ToggleQuantize {
        /// The deck.
        deck: u32,
    },
    /// A beat-roll of a deck was switched on or off.
    ///
    /// The pad that runs switches the beat-roll off again.
    ToggleBeatRoll {
        /// The deck.
        deck: u32,
        /// The size of the beat-roll in beats: 0.25, 0.5, 1 or 2.
        beats: f32,
    },
    /// The time readout of a deck was switched.
    ///
    /// The deck shows the time that is left by default; the DJ switches
    /// to the elapsed time with a click on the readout.
    ToggleTimeDisplay {
        /// The deck.
        deck: u32,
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
    /// The separation runs in the background; the deck stays playable.
    SeparateStems(usize),
    /// The separation of a track finished.
    ///
    /// The deck is only filled when it still holds that track: a late
    /// separation changes nothing.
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
    /// The curve of the crossfader was changed; the curve is the shape
    /// of the blend between the two decks (MIXER-003).
    SetCrossfaderCurve(CrossfaderCurve),
    /// The master gain was set.
    SetMasterGain {
        /// The new gain, 0.0 … 1.0.
        value: f32,
    },
    /// The panic mute was engaged or released.
    TogglePanicMute,
    /// The clip latch of the master output was reset: a click on the
    /// badge of the meter acknowledges a clip.
    ResetClipLatch,
    /// The clip latch of a channel strip was reset: a click on the badge
    /// of a deck acknowledges a clip of that channel.
    ResetDeckClipLatch(usize),
    /// The cue source of a deck was switched.
    ///
    /// The deck is named by its place in the studio: 0 = deck A, 1 = deck B.
    /// A cued deck is heard in the headphones before its fader (AUDIO-009).
    ToggleDeckCue(usize),
    /// The key lock of a deck was switched; with the lock engaged the
    /// tempo fader changes the tempo without changing the musical key
    /// of the track (DECK-006).
    ToggleKeyLock(usize),
    /// The blend of the cue bus was set; the value mixes what the
    /// headphones carry: 0.0 = cue only, 1.0 = master only.
    SetCueMix(f32),
    /// The gain of the cue bus was set; the value scales the cue bus:
    /// 0.0 = muted, 1.0 = unity.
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
    /// A parameter of the modulated effects of the rack of a deck was set.
    ///
    /// The flanger and the phaser share their shape: the parameter says
    /// which of their values moved.
    SetFxParameter {
        /// The deck.
        deck: u32,
        /// The parameter that moved.
        parameter: FxParameter,
        /// The new value of the parameter.
        value: f32,
    },
    /// Another effect of the rack of a deck was put in front.
    ///
    /// The switch changes nothing in the sound: it says which effect the
    /// controls of the rack belong to.
    SelectFxSlot {
        /// The deck.
        deck: u32,
        /// The effect the rack shows from now on.
        slot: FxSlot,
    },
    /// The wet/dry mix of the effect rack of a deck was set; the mix
    /// scales the wet share of both effects of the deck.
    SetFxMix {
        /// The deck.
        deck: u32,
        /// The new wet mix of the rack, 0.0 … 1.0.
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
    /// A deck was synchronised to the other deck; the deck is named by
    /// its place in the studio: 0 = deck A, 1 = deck B.
    SyncDeck(usize),
    /// A deck jumped to a musical phrase of its track (BPM-004).
    ///
    /// The phrase is named by its number, counted from the first
    /// phrase of the track.  The jump lands on the downbeat of the
    /// phrase, so it is sample accurate.
    JumpToPhrase {
        /// The deck.
        deck: u32,
        /// The number of the phrase, counted from the first one.
        phrase: u32,
    },
    /// A deck jumped to the next drop of its track; the jump lands on
    /// the downbeat of the drop.
    JumpToNextDrop {
        /// The deck.
        deck: u32,
    },
    /// A deck jumped by a number of bars of the beatgrid; the jump
    /// lands on a downbeat of the phrase the deck is playing.
    PhraseJump {
        /// The deck.
        deck: u32,
        /// The number of bars, negative for backwards.
        bars: i32,
    },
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
    /// The resonance of the filter of a deck was put back to the default.
    ResetFilterResonance(usize),
    /// The equaliser of a deck was put back to unity.
    ResetDeckEq(usize),
    /// The crossfader was put back to the centre.
    ResetCrossfader,
    /// The recording of a transition macro was started: from now on every
    /// control change of the user is written into the event list of the
    /// macro (MACRO-001).
    StartMacroRecord,
    /// The recording of a transition macro was stopped: the macro is written
    /// into the store of the macros (MACRO-002).
    StopMacroRecord,
    /// The name of the macro that is recorded was changed; without a name the
    /// macro keeps the name of the studio.
    MacroNameChanged(String),
    /// The replay of a macro of the store was started; the message carries
    /// the identifier of the macro.
    StartMacroReplay(String),
    /// The replay of the running macro was stopped.
    StopMacroReplay,
    /// A macro of the store was removed; the message carries the identifier
    /// of the macro.
    DeleteMacro(String),
    /// The replay of a macro was started on behalf of an external agent.
    ///
    /// The message carries the identifier of the macro, the deck the
    /// replay is anchored to and the place where the studio writes the
    /// outcome of the start (PLUG-007 criterion 3).
    StartMacroReplayForAgent {
        /// The identifier of the macro.
        id: String,
        /// The deck the replay is anchored to; `None` lets the studio
        /// choose the deck that plays.
        deck: Option<u32>,
        /// The outcome of the start, written by the studio.
        outcome: Arc<Mutex<Option<Result<(), String>>>>,
    },
    /// The list of the macros of the store was read again.
    ///
    /// The message is sent after a macro was written into the store from
    /// outside the studio.
    RefreshMacroList,
    /// A macro of the store was armed on a deck (MACRO-003).
    ///
    /// The macro waits for the next phrase of the track on the deck — for
    /// the next downbeat of the beatgrid when the track has no phrases —
    /// and fires by itself when the playhead reaches it.
    ArmMacroAtPhrase {
        /// The identifier of the macro.
        id: String,
        /// The deck the macro waits for.
        deck: u32,
    },
    /// The armed macro was taken back.
    ///
    /// The macro stays in the store; only the arming is gone.
    CancelArmedMacro,
    /// A built-in transition of the studio was fired (MACRO-005).
    ///
    /// The message carries the mode of the transition and the deck the
    /// crossfader moves towards.  The studio builds the macro, anchors it
    /// to the deck that plays and replays it at once.
    StartTransitionMacro {
        /// The mode of the transition.
        mode: TransitionMode,
        /// The deck the crossfader moves towards.
        target_deck: u32,
    },
    /// The studio blends into the other deck because a track ends soon.
    ///
    /// The message starts the other deck when it waits with a track and
    /// runs a smooth blend into it.  A deck without a track is refused
    /// with a notice.
    RescueBlend {
        /// The deck whose track ends soon.
        from_deck: usize,
    },
    /// The focus was put on a deck.
    ///
    /// The deck is named by its place in the studio: 0 = deck A,
    /// 1 = deck B.  A deck that is not there is refused.
    SetFocusedDeck(usize),
    /// The focus moved to the other deck.
    ToggleFocusedDeck,
    /// A sample is loaded into a pad of the performance sampler.
    ///
    /// The pad is named by its number: 0 = pad 1 … 3 = pad 4.
    LoadSample {
        /// The pad the sample is loaded into.
        slot: u8,
        /// The file of the sample.
        path: PathBuf,
    },
    /// The worker thread finished loading a sample into a pad.
    ///
    /// The pad is only filled when it still holds the file of the request.
    SampleLoaded {
        /// The load the result belongs to.
        request: SampleRequest,
        /// The outcome of the load.
        result: Result<(), String>,
    },
    /// A pad of the performance sampler is triggered.
    TriggerSample {
        /// The pad that is triggered.
        slot: u8,
    },
    /// A pad of the performance sampler is stopped.
    StopSample {
        /// The pad that is stopped.
        slot: u8,
    },
    /// The gain of a pad of the performance sampler was set.
    SetSampleGain {
        /// The pad the gain belongs to.
        slot: u8,
        /// The new linear gain, 0.0 … 2.0.
        gain: f32,
    },
    /// The loop of a pad of the performance sampler was switched on or off.
    ToggleSampleLoop {
        /// The pad the loop belongs to.
        slot: u8,
    },
    /// The choke of a pad of the performance sampler was switched on or off.
    ToggleSampleChoke {
        /// The pad the choke belongs to.
        slot: u8,
    },
    /// The clock of the interface ticked.
    Tick,
    /// The recording of the master mix was started or stopped.
    ///
    /// The message is a switch (RECORD-001).
    ToggleRecording,
}
