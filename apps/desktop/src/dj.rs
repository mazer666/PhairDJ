// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj.rs — the DJ studio: two decks and the mixer, driven by the real engine.
//!
//! The module owns the state of the performance surface and the messages
//! that change it.  Every control of the studio is forwarded to the real
//! `phairdj-audio` engine; nothing here simulates a mixer.
//!
//! Two rules hold throughout:
//!
//!   * the application starts without an engine.  A machine without an
//!     audio device still gets a window, the interface stays usable and
//!     the reason is shown (`EngineStatus::Unavailable`);
//!   * the state of the interface is always the truth about what the
//!     interface asked the engine to do.  A command that the engine
//!     refused is reported in `errors` instead of being hidden.
//!
//! The beatgrid of a track is part of that state: a deck knows the frame
//! of its first beat, the sample rate the grid refers to and whether the
//! detector trusted its own estimate.  A track that is loaded without a
//! known grid is analysed in the background; the result arrives later as
//! `DjMessage::AnalysisReady` and fills the deck.
//!
//! The engine calls themselves are listed in `dispatched`.  The list is
//! what the tests read: it proves which command left the interface for
//! which deck.

use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use phairdj_audio::{Engine, EngineConfig, EqBand, StereoLevels};

pub use audio_config::{
    audio_configuration, AudioConfiguration, SUPPORTED_BUFFER_SIZES, SUPPORTED_SAMPLE_RATES,
};

pub use fx::{EchoDivision, ECHO_DIVISIONS};

pub use messages::{DjMessage, EngineCommand};
pub use types::{
    sanitize_pitch_range, DeckState, EngineStatus, LoadedTrack, MixerMode, MixerState,
    DEFAULT_CUE_GAIN, DEFAULT_CUE_MIX, DEFAULT_PITCH_RANGE_PCT, HOT_CUE_SLOTS, LOOP_BEAT_SIZES,
    MAX_CUE_GAIN, NO_STEMS_NOTICE, STEM_COUNT, STEM_NAMES,
};

/// The index of deck A.
pub const DECK_A: u32 = 0;

/// The index of deck B.
pub const DECK_B: u32 = 1;

/// The number of waveform bins that are computed for a deck.
///
/// The number is a compromise between the resolution of the drawn
/// waveform and the time the analysis takes.
pub const WAVEFORM_BINS: u32 = 1600;

/// The slot of the main cue point of a deck.
///
/// The cue button of the transport uses this slot; the four hot cue
/// pads of a deck use the slots zero to three.
pub const MAIN_CUE_SLOT: u32 = 4;

/// The slowest playback speed the engine accepts.
pub const TEMPO_MIN: f32 = 0.5;

/// The fastest playback speed the engine accepts.
pub const TEMPO_MAX: f32 = 2.0;

/// The step of one nudge of the tempo.
pub const TEMPO_NUDGE: f32 = 0.01;

// ---------------------------------------------------------------------------
// Deck and mixer
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// The state of the DJ studio.
pub struct DjState {
    /// The engine, when it could be created.
    engine: Option<Arc<Engine>>,
    /// The state of the engine.
    status: EngineStatus,
    /// The sample rate the engine runs at.
    sample_rate: u32,
    /// The buffer size the engine runs at.
    buffer_size: u32,
    /// The two decks.
    decks: [DeckState; 2],
    /// The mixer.
    mixer: MixerState,
    /// The library database the beatgrids are read from and written to.
    library_path: Option<PathBuf>,
    /// The commands that were dispatched to the engine.
    dispatched: Vec<EngineCommand>,
    /// The errors the engine reported.
    errors: Vec<String>,
    /// The status message of the last action that is not an error.
    ///
    /// A message like "the deck cannot be synced, the tempo is
    /// unknown" belongs here: it is a fact about the session, not a
    /// failure of the engine.
    notice: Option<String>,
    /// The number of underruns the engine counted.
    underruns: u64,
}

impl std::fmt::Debug for DjState {
    /// The state without the engine: the engine has no readable state
    /// and its handle is not part of the interface.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DjState")
            .field("status", &self.status)
            .field("sample_rate", &self.sample_rate)
            .field("buffer_size", &self.buffer_size)
            .field("decks", &self.decks)
            .field("mixer", &self.mixer)
            .field("dispatched", &self.dispatched)
            .field("errors", &self.errors)
            .field("notice", &self.notice)
            .field("underruns", &self.underruns)
            .finish()
    }
}

impl DjState {
    /// Build the studio and try to start the engine.
    ///
    /// The start never fails: a machine without an audio device gets a
    /// studio without an engine and a reason on the screen.
    ///
    /// The studio uses the default configuration of the engine; the
    /// application uses [`DjState::with_audio`], which takes the
    /// configuration from the settings of the user.
    #[allow(dead_code)]
    pub fn new() -> Self {
        let config = EngineConfig::default();
        Self::with_engine_config(config, DEFAULT_PITCH_RANGE_PCT)
    }

    /// Build the studio with the audio configuration of the settings.
    ///
    /// The engine is opened with the sample rate and the buffer size of
    /// the settings; the decks start with the range of the tempo fader
    /// the settings name.
    pub fn with_audio(audio: &AudioConfiguration, pitch_range_pct: f32) -> Self {
        Self::with_engine_config(audio.engine, pitch_range_pct)
    }

    /// Build the studio with an engine configuration and a pitch range.
    fn with_engine_config(config: EngineConfig, pitch_range_pct: f32) -> Self {
        let sample_rate = config.sample_rate;
        let buffer_size = config.buffer_size;

        let (engine, status) = match Engine::new(config) {
            Ok(engine) => {
                let engine = Arc::new(engine);
                // The neutral mixer is applied once, so the engine and
                // the interface start from the same state.
                engine.set_crossfader(0.5);
                engine.set_master_gain(1.0);
                engine.set_cue_mix(DEFAULT_CUE_MIX);
                engine.set_cue_gain(DEFAULT_CUE_GAIN);
                engine.set_fader(DECK_A, 1.0);
                engine.set_fader(DECK_B, 1.0);
                (Some(engine), EngineStatus::Ready)
            }
            Err(error) => (
                None,
                EngineStatus::Unavailable(format!(
                    "The audio engine could not be started ({error})."
                )),
            ),
        };

        Self {
            engine,
            status,
            sample_rate,
            buffer_size,
            decks: [
                DeckState::with_pitch_range(DECK_A, pitch_range_pct),
                DeckState::with_pitch_range(DECK_B, pitch_range_pct),
            ],
            mixer: MixerState::new(),
            library_path: None,
            dispatched: Vec::new(),
            errors: Vec::new(),
            notice: None,
            underruns: 0,
        }
    }

    /// A studio without an engine.
    #[allow(dead_code)]
    ///
    /// The tests use it to check that the interface stays consistent
    /// when the engine is missing, for example on a machine without an
    /// audio device.
    pub fn without_engine() -> Self {
        let config = EngineConfig::default();
        Self {
            engine: None,
            status: EngineStatus::Unavailable(
                "The audio engine could not be started (no audio device).".to_string(),
            ),
            sample_rate: config.sample_rate,
            buffer_size: config.buffer_size,
            decks: [
                DeckState::with_pitch_range(DECK_A, DEFAULT_PITCH_RANGE_PCT),
                DeckState::with_pitch_range(DECK_B, DEFAULT_PITCH_RANGE_PCT),
            ],
            mixer: MixerState::new(),
            library_path: None,
            dispatched: Vec::new(),
            errors: Vec::new(),
            notice: None,
            underruns: 0,
        }
    }

    /// The two decks.
    #[allow(dead_code)]
    pub fn decks(&self) -> &[DeckState; 2] {
        &self.decks
    }

    /// One deck.
    pub fn deck(&self, index: u32) -> &DeckState {
        &self.decks[index as usize % self.decks.len()]
    }

    /// One deck, addressed by its place in the studio.
    ///
    /// The messages of the interface name a deck by its place: 0 is
    /// deck A, 1 is deck B.  A place without a deck is `None`, so an
    /// unknown deck is ignored instead of silently changing the other
    /// one.
    pub(super) fn deck_at(&self, index: usize) -> Option<&DeckState> {
        self.decks.get(index)
    }

    /// The mixer.
    pub fn mixer(&self) -> &MixerState {
        &self.mixer
    }

    /// The state of the engine.
    pub fn status(&self) -> &EngineStatus {
        &self.status
    }

    /// The commands that were dispatched to the engine.
    #[allow(dead_code)]
    pub fn dispatched(&self) -> &[EngineCommand] {
        &self.dispatched
    }

    /// The errors the engine reported.
    #[allow(dead_code)]
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// The last error, when there is one.
    pub fn last_error(&self) -> Option<&str> {
        self.errors.last().map(String::as_str)
    }

    /// The status message of the last action, when there is one.
    ///
    /// The message is not an error: it tells the user what the studio
    /// did or why it could not do it.
    pub fn last_notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Report what the studio did about the session.
    ///
    /// The window uses it for the actions it carries out itself, like
    /// the loading of a dropped file.
    pub fn set_notice(&mut self, message: impl Into<String>) {
        self.notice = Some(message.into());
    }

    /// The number of underruns the engine counted.
    pub fn underruns(&self) -> u64 {
        self.underruns
    }

    /// The sample rate the engine runs at.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The buffer size the engine runs at.
    pub fn buffer_size(&self) -> u32 {
        self.buffer_size
    }

    /// True when the engine is running.
    pub fn is_ready(&self) -> bool {
        self.status.is_ready()
    }

    /// The library database the beatgrids are read from and written to.
    ///
    /// Without a database the studio analyses a track but stores
    /// nothing: the deck still shows the tempo of the file.
    pub fn set_library_path(&mut self, path: PathBuf) {
        self.library_path = Some(path);
    }

    /// The library database of the studio, when there is one.
    pub fn library_path(&self) -> Option<&std::path::Path> {
        self.library_path.as_deref()
    }

    /// One deck, mutably.
    fn deck_mut(&mut self, index: u32) -> Option<&mut DeckState> {
        self.decks.get_mut(index as usize)
    }

    /// Read the live state of the engine into the decks.
    ///
    /// Called by the tick of the interface; it is the only place where
    /// the playhead and the level meters are refreshed.
    pub fn refresh(&mut self) {
        let Some(engine) = self.engine.clone() else {
            return;
        };

        for index in 0..self.decks.len() {
            let deck = index as u32;
            let position = engine.position(deck);
            let playing = engine.is_playing(deck);
            let levels = engine.deck_levels(deck).unwrap_or(StereoLevels::SILENT);

            if let Some(slot) = self.deck_mut(deck) {
                slot.position_frames = position;
                slot.playing = playing;
                slot.levels = levels;
            }
        }

        self.mixer.master_levels = engine.master_levels().unwrap_or(StereoLevels::SILENT);
        self.underruns = engine.underrun_count();
    }
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Update
// ---------------------------------------------------------------------------

/// Answer a message of the studio.
pub fn update(state: &mut DjState, message: DjMessage) -> Task<DjMessage> {
    match message {
        DjMessage::LoadTrack { deck, track } => state.load_track(deck, track),
        DjMessage::WaveformReady { deck, peaks } => {
            if let Some(slot) = state.deck_mut(deck) {
                slot.peaks = peaks;
            }
            Task::none()
        }
        DjMessage::AnalysisReady {
            deck,
            track_id,
            path,
            result,
        } => {
            beatgrid::apply_analysis(state, deck, track_id, path, result);
            Task::none()
        }
        DjMessage::HalveBpm { deck } => {
            beatgrid::halve_bpm(state, deck);
            Task::none()
        }
        DjMessage::DoubleBpm { deck } => {
            beatgrid::double_bpm(state, deck);
            Task::none()
        }
        DjMessage::TogglePlay { deck } => {
            state.toggle_play(deck);
            Task::none()
        }
        DjMessage::Seek { deck, frame } => {
            state.seek(deck, frame);
            Task::none()
        }
        DjMessage::SetTempo { deck, ratio } => {
            state.set_tempo(deck, ratio);
            Task::none()
        }
        DjMessage::NudgeTempo { deck, delta } => {
            state.nudge_tempo(deck, delta);
            Task::none()
        }
        DjMessage::CyclePitchRange { deck } => {
            state.cycle_pitch_range(deck);
            Task::none()
        }
        DjMessage::SetFader { deck, value } => {
            state.set_fader(deck, value);
            Task::none()
        }
        DjMessage::SetEq { deck, band, gain } => {
            state.set_eq(deck, band, gain);
            Task::none()
        }
        DjMessage::ToggleEqKill { deck, band } => {
            state.toggle_eq_kill(deck, band);
            Task::none()
        }
        DjMessage::SetFilter { deck, value } => {
            state.set_filter(deck, value);
            Task::none()
        }
        DjMessage::SetCue { deck } => {
            state.set_cue(deck);
            Task::none()
        }
        DjMessage::JumpToCue { deck } => {
            state.jump_to_cue(deck);
            Task::none()
        }
        DjMessage::HotCuePad { deck, slot } => {
            state.press_hot_cue_pad(deck, slot);
            Task::none()
        }
        DjMessage::ClearHotCue { deck, slot } => {
            state.clear_hot_cue(deck, slot);
            Task::none()
        }
        DjMessage::ToggleLoop { deck } => {
            state.toggle_loop(deck);
            Task::none()
        }
        DjMessage::SetLoopBeats { deck, beats } => {
            state.set_loop_beats(deck, beats);
            Task::none()
        }
        DjMessage::SetStemGain { deck, stem, gain } => {
            state.set_stem_gain(deck, stem, gain);
            Task::none()
        }
        DjMessage::ToggleStemMute { deck, stem } => {
            state.toggle_stem_mute(deck, stem);
            Task::none()
        }
        DjMessage::SetMixerMode { deck, mode } => {
            state.set_mixer_mode(deck, mode);
            Task::none()
        }
        DjMessage::SetCrossfader { value } => {
            state.set_crossfader(value);
            Task::none()
        }
        DjMessage::SetMasterGain { value } => {
            state.set_master_gain(value);
            Task::none()
        }
        DjMessage::TogglePanicMute => {
            state.toggle_panic_mute();
            Task::none()
        }
        DjMessage::ToggleDeckCue(index) => {
            state.toggle_deck_cue(index);
            Task::none()
        }
        DjMessage::SetCueMix(value) => {
            state.set_cue_mix(value);
            Task::none()
        }
        DjMessage::SetCueGain(value) => {
            state.set_cue_gain(value);
            Task::none()
        }
        DjMessage::SetFxEchoWet { deck, value } => {
            state.set_fx_echo_wet(deck, value);
            Task::none()
        }
        DjMessage::SetFxEchoFeedback { deck, value } => {
            state.set_fx_echo_feedback(deck, value);
            Task::none()
        }
        DjMessage::SetFxEchoDivision { deck, division } => {
            state.set_fx_echo_division(deck, division);
            Task::none()
        }
        DjMessage::SetFxReverbWet { deck, value } => {
            state.set_fx_reverb_wet(deck, value);
            Task::none()
        }
        DjMessage::SetFxReverbDecay { deck, value } => {
            state.set_fx_reverb_decay(deck, value);
            Task::none()
        }
        DjMessage::ClearDeckFx { deck } => {
            state.clear_fx(deck);
            Task::none()
        }
        DjMessage::ToggleFxPanel { deck } => {
            state.toggle_fx_panel(deck);
            Task::none()
        }
        DjMessage::SyncDeck(index) => {
            state.sync_deck(index);
            Task::none()
        }
        DjMessage::ResetTempo(index) => {
            state.reset_tempo(index);
            Task::none()
        }
        DjMessage::ResetFilter(index) => {
            state.reset_filter(index);
            Task::none()
        }
        DjMessage::ResetDeckEq(index) => {
            state.reset_deck_eq(index);
            Task::none()
        }
        DjMessage::ResetCrossfader => {
            state.reset_crossfader();
            Task::none()
        }
        DjMessage::Tick => {
            state.refresh();
            Task::none()
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Compute the waveform of a deck in a worker thread.
///
/// The analysis decodes the whole file, so it must not run on the
/// thread that draws the window.
fn waveform_task(engine: Arc<Engine>, deck: u32) -> Task<DjMessage> {
    Task::perform(
        async move {
            let (sender, receiver) = iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let peaks = engine.compute_waveform(deck, WAVEFORM_BINS).ok();
                let _ = sender.send(peaks);
            });
            receiver.await.ok().flatten()
        },
        move |peaks| DjMessage::WaveformReady { deck, peaks },
    )
}

/// The name of a deck for the messages.
fn deck_label(deck: u32) -> &'static str {
    match deck {
        DECK_A => "A",
        DECK_B => "B",
        _ => "?",
    }
}

mod audio_config;
mod beatgrid;
mod fx;
mod handles;
mod hot_cues;
mod loops;
mod messages;
mod pitch;
mod stems;
mod types;

#[cfg(test)]
mod beatgrid_tests;
#[cfg(test)]
mod controls_tests;
#[cfg(test)]
mod cue_tests;
#[cfg(test)]
mod fx_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod performance_tests;
#[cfg(test)]
mod tests;
