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
//!   * the application starts without an engine: a machine without an
//!     audio device still gets a window and the reason is shown;
//!   * the state of the interface is the truth about what the interface
//!     asked the engine to do; a refused command is reported in `errors`.
//!
//! The beatgrid of a track is part of that state: a deck knows the frame
//! of its first beat and the sample rate the grid refers to.  A track
//! that is loaded without a known grid is analysed in the background;
//! the result arrives later as `DjMessage::AnalysisReady`.
//!
//! The engine calls themselves are listed in `dispatched`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::Task;
use phairdj_audio::{Engine, EqBand, StereoLevels};
use phairdj_core::config::AutoGainSettings;
use phairdj_core::{StemsSettings, TrackId};

pub use audio_config::{
    audio_configuration, configured_cue_device, configured_output_device, stream_settings,
    AudioPreset, SUPPORTED_BUFFER_SIZES, SUPPORTED_SAMPLE_RATES,
};
pub use background_messages::BackgroundMessage;
pub use beat_counter::{deck_beat_position, BEATS_PER_BAR};
pub use beatgrid::BEAT_JUMP_BEATS;
pub use beatgrid_edit::BEATGRID_SHIFT_MS;
pub use commands::EngineCommand;
pub use crossfader::{config_curve, curve_label, curve_name, engine_curve, next_curve};
pub use engine_status::EngineStatus;
pub use eq_readout::eq_gain_label;
pub use filter::{
    filter_resonance_label, DEFAULT_FILTER_RESONANCE, MAX_FILTER_RESONANCE, MIN_FILTER_RESONANCE,
};
pub use filter_readout::{filter_is_flat, filter_readout};
pub use fx::{EchoDivision, FxSlot, ECHO_DIVISIONS, ECHO_FEEDBACK_MAX, REVERB_DECAY_MAX};
pub use fx_modulation::{
    FxParameter, MODULATION_DEPTH_MAX, MODULATION_FEEDBACK_MAX, MODULATION_RATE_MAX_HZ,
    MODULATION_RATE_MIN_HZ,
};
pub use harmonic::HarmonicRelation;
pub use loaded_track::LoadedTrack;
pub use loudness::LoudnessMeasurement;
pub use lyrics::active_line_index;
pub use macro_arm::ArmedMacro;
pub use macro_studio::macro_root_in;
pub use macro_transition::transition_target_deck;
pub use macros::MacroState;
pub use messages::DjMessage;
pub use meters::{
    clip_badge_label, is_limiter_active, linear_to_dbfs, meter_fraction, meter_zone, scale_label,
    MeterZone, METER_AMBER_DBFS, METER_RED_DBFS, METER_SCALE_LABELS,
};
pub use mixer_session::MixerSession;
pub use mixer_state::{MixerMode, MixerState, MAX_CUE_GAIN};
#[allow(unused_imports)]
pub use phairdj_core::config::{
    next_pitch_range, sanitize_pitch_range, DEFAULT_PITCH_RANGE_PCT, MAX_PITCH_RANGE_PCT,
    MIN_PITCH_RANGE_PCT, PITCH_RANGE_OPTIONS,
};
pub use phairdj_core::config::{PlatterSettings, JOG_BEND_MAX_DEFAULT, JOG_BEND_MIN_DEFAULT};
pub use phrases::{PhraseMarker, SectionKind, PHRASE_BARS};
pub use readback::EngineSnapshot;
pub use recorder::{recording_button_label, RecordingState};
pub use reopen::ReopenOutcome;
pub use sampler::{
    SamplerPadState, SamplerState, MAX_SAMPLE_GAIN, MIN_SAMPLE_GAIN, SAMPLER_SLOT_COUNT,
};
pub use slip::BEAT_ROLL_BEATS;
pub use telemetry::TelemetryRow;
pub use time_display::time_label;
pub use trim::{trim_label, MAX_TRIM, MIN_TRIM};
pub use types::{
    DeckState, HOT_CUE_SLOTS, LOOP_BEAT_SIZES, NO_LOCAL_LYRICS_NOTICE, NO_STEMS_NOTICE, STEM_COUNT,
    STEM_NAMES,
};
pub use update::update;
pub use waveform::WaveformRequest;

/// The index of deck A and the index of deck B are the ones of the
/// shared vocabulary; the studio names its decks the same way.
pub use phairdj_core::{DECK_A, DECK_B, DECK_COUNT};

/// The interval of the tick of the studio.
///
/// The tick reads the engine, moves the macros forward and lets the
/// meters fall.  The clock of the studio is the one place that knows
/// how often that happens.
pub const TICK_INTERVAL: Duration = Duration::from_millis(33);

/// The number of waveform bins that are computed for a deck.
///
/// The number is a compromise between the resolution of the drawn
/// waveform and the time the analysis takes.
pub const WAVEFORM_BINS: u32 = 1600;

/// The slowest playback speed the engine accepts.
pub const TEMPO_MIN: f32 = 0.5;

/// The fastest playback speed the engine accepts.
pub const TEMPO_MAX: f32 = 2.0;

/// The step of one nudge of the tempo.
pub const TEMPO_NUDGE: f32 = 0.01;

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
    /// The deck that has the focus.
    ///
    /// The focus is the deck the DJ works with: the library loads onto
    /// it, the header of the deck shows it and the Tab key and the
    /// MIDI button move it.
    focused_deck: usize,
    /// The musical phrases of the track on each deck (BPM-004).
    ///
    /// The phrases are read again whenever the beatgrid or the waveform
    /// of a deck arrives; a deck without one of them has no phrases.
    phrases: [Vec<PhraseMarker>; 2],
    /// The waveform extraction each deck waits for.
    ///
    /// The cell holds the request of the track that is on the deck.  A
    /// worker thread reads it before it decodes the file: a deck that
    /// holds another track in the meantime is not decoded again.
    waveform_requests: [waveform::WaveformCell; 2],
    /// The mixer.
    mixer: MixerState,
    /// The settings of the platter and the vinyl brake.
    ///
    /// The length of the ramp of the brake and the range of the jog
    /// bend come from the settings of the user; the studio keeps them
    /// so that the platter always works with the limits the DJ chose.
    platter: PlatterSettings,
    /// The performance sampler: four pads of short samples.
    sampler: SamplerState,
    /// The file the kit of the performance sampler is written to.
    ///
    /// The application knows the directories of the platform; the studio
    /// alone does not touch the disk until the path is known.
    sampler_kit_path: Option<PathBuf>,
    /// True while the kit of the user may be written.
    ///
    /// A kit that could not be read belongs to the user: it is left
    /// alone until the user repairs or removes it.
    sampler_kit_writable: bool,
    /// The pads that wait for the background load of their sample.
    ///
    /// The cell holds the pads of the kit of the user whose file is on
    /// the disk: the samples are decoded on worker threads, so the
    /// window keeps drawing while the kit is restored.
    sampler_restore_pending: Vec<(u8, PathBuf)>,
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
    /// The truth of the engine as the tick of the studio read it last.
    ///
    /// The snapshot is kept as it was read, so that the diagnostics panel
    /// and the exported report can show what the engine really said — not
    /// what the interface believes about it (DECK-001, DOC-004).
    latest_snapshot: EngineSnapshot,
    /// The track that is previewed on the cue bus (LIB-010).
    ///
    /// The studio holds the track the engine previews, so that the
    /// button of the track knows that it has to stop the preview.  The
    /// value is cleared when the engine says that no preview runs any
    /// more: a preview that ends by itself leaves no accent behind.
    previewing_track: Option<TrackId>,
    /// The output device the engine plays through.
    ///
    /// `None` means the device of the system.
    output_device: Option<String>,
    /// The cue device the settings name.
    ///
    /// `None` means the headphone cue plays through the main output.
    cue_device: Option<String>,
    /// The device the headphone cue really plays through.
    ///
    /// `None` means the main output.  The device differs from
    /// [`Self::cue_device`] when a device could not be opened and the
    /// cue bus moved back into the main output.
    active_cue_device: Option<String>,
    /// True when the engine plays the cue bus through a second stream.
    ///
    /// The second stream exists when the cue device differs from the
    /// device of the main output.
    has_cue_output: bool,
    /// The warnings of the start of the engine.
    ///
    /// A device of the settings that is not there any more lands here:
    /// the engine fell back to the device of the system and the user
    /// has to know why the sound comes out of another speaker.
    warnings: Vec<String>,
    /// The macro engine: the recorder, the running replay and the
    /// store of the macros (MACRO-001, MACRO-002, MACRO-007).
    macros: MacroState,
    /// The macro that waits for the phrase of a deck (MACRO-003).
    ///
    /// The armed macro fires as soon as the playhead of its deck
    /// reaches the next boundary of the track.
    armed_macro: Option<ArmedMacro>,
    /// The folder the lyrics cache of the studio lives in.
    ///
    /// The folder holds the lyrics that were resolved on this machine;
    /// it belongs to the user and nothing in it is sent anywhere.
    lyrics_cache_dir: Option<PathBuf>,
    /// The folder the separated stems of the studio live in.
    ///
    /// The folder holds the stems that were separated on this machine:
    /// one folder per track with the four stem files in it.
    stems_cache_dir: PathBuf,
    /// The settings of the stem separation; they come from the settings
    /// of the user: the parallel jobs decide how much CPU it takes.
    stems_settings: StemsSettings,
    /// The settings of the loudness based auto gain.
    ///
    /// They come from the settings of the user: the target loudness
    /// decides how loud a track plays after it was loaded.
    auto_gain: AutoGainSettings,
    /// The master mix recorder of the studio (RECORD-001).
    ///
    /// The recorder writes the master output of the engine into a file
    /// of the user; the state says what the recorder does right now.
    recording: RecordingState,
    /// The folder the recordings of the user are written into.
    ///
    /// The application knows the folders of the platform; the studio
    /// alone does not touch the disk until the path is known.
    recordings_dir: Option<PathBuf>,
    /// The tempo the studio assumes when a deck has no known tempo.
    ///
    /// It comes from the settings of the user; the beat-roll and the
    /// beat jump need a tempo before the analysis of a track is done.
    fallback_bpm: f32,
    /// The number of seconds before the end of a track in which the
    /// studio warns.
    ///
    /// The threshold comes from the settings of the user; the readout of
    /// a deck and the alert of the mixer share it.
    ending_soon_seconds: f32,
    /// The ranges the tempo fader of a deck can be switched to.
    ///
    /// The list comes from the settings of the user (DECK-006); the
    /// shipped ranges are +-8 %, +-16 % and +-100 %.
    pitch_range_options: Vec<f32>,
    /// The zoom factor of the phase waveform strip.
    ///
    /// The factor says how many seconds the strip shows on each side
    /// of the playhead; it is one of the shipped levels and starts at
    /// 1x.
    phase_zoom_factor: f32,
    /// The tracks that played in this session.
    ///
    /// The studio remembers the tracks of the library that played, so
    /// that the DJ sees which of them he already played.  The history
    /// belongs to the run of the program: it is never written to the
    /// disk and it is gone when the studio closes.
    played_tracks: HashSet<TrackId>,
    /// The deck whose clone waits for the confirmation of the user.
    ///
    /// The value names the source deck of the clone: the other deck
    /// plays, so the studio asks the user before it replaces the track
    /// of a deck that is heard in the room.
    pending_clone: Option<usize>,
}

impl DjState {
    /// The two decks.
    #[allow(dead_code)]
    pub fn decks(&self) -> &[DeckState; 2] {
        &self.decks
    }

    /// One deck.
    pub fn deck(&self, index: u32) -> &DeckState {
        &self.decks[index as usize % self.decks.len()]
    }

    /// The keys that are on the decks.
    ///
    /// A deck without a track, or with a track whose key the library
    /// does not know, adds nothing to the list: the list is the
    /// reference of the harmonic fit of the library.
    pub fn deck_keys(&self) -> Vec<&str> {
        self.decks
            .iter()
            .filter_map(|deck| deck.key.as_deref())
            .collect()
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

    /// The phrases of the track on a deck.
    ///
    /// The list is empty when the deck has no track, no beatgrid or no
    /// waveform: the studio does not guess the form of a track it
    /// cannot measure.
    pub fn phrases(&self, deck: u32) -> &[PhraseMarker] {
        let index = deck as usize % self.phrases.len();
        &self.phrases[index]
    }

    /// The next drop of the track on a deck, when it lies ahead of the
    /// playhead.
    ///
    /// The strip of the phrases uses it to know whether the jump to the
    /// next drop is possible at all.
    pub fn next_drop(&self, deck: u32) -> Option<&PhraseMarker> {
        phrases::next_drop_ahead(self.deck(deck), self.phrases(deck))
    }

    /// The phrases of a deck, mutably.
    pub(super) fn phrase_slot_mut(&mut self, deck: u32) -> Option<&mut Vec<PhraseMarker>> {
        let index = deck as usize % self.phrases.len();
        self.phrases.get_mut(index)
    }

    /// The cell that holds the waveform extraction of a deck.
    ///
    /// The cell is the answer of the deck to the worker thread: it holds
    /// the request of the track that is on the deck.
    pub(super) fn waveform_cell(&self, deck: u32) -> Option<waveform::WaveformCell> {
        self.waveform_requests
            .get(deck as usize % self.waveform_requests.len())
            .cloned()
    }

    /// The waveform extraction a deck waits for.
    ///
    /// The answer is `None` when the deck holds no track.
    #[allow(dead_code)]
    pub fn waveform_request(&self, deck: u32) -> Option<WaveformRequest> {
        let cell = self.waveform_cell(deck)?;
        let waiting = cell.lock().unwrap_or_else(|error| error.into_inner());
        waiting.clone()
    }

    /// The state of the engine.
    pub fn status(&self) -> &EngineStatus {
        &self.status
    }

    /// The engine of the studio, when it runs.
    ///
    /// The answer is `None` on a machine without an audio device.
    #[allow(dead_code)]
    pub(super) fn engine(&self) -> Option<&Arc<Engine>> {
        self.engine.as_ref()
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

    /// The ranges the tempo fader of a deck can be switched to.
    ///
    /// The list is the one of the settings of the user; a list without a
    /// usable value falls back to the shipped ranges.
    pub fn set_pitch_range_options(&mut self, options: Vec<f32>) {
        self.pitch_range_options = options;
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

    /// The output device the engine plays through.
    ///
    /// `None` means the device of the system.
    pub fn output_device(&self) -> Option<&str> {
        self.output_device.as_deref()
    }

    /// The cue device the settings name.
    ///
    /// `None` means the headphone cue plays through the main output.
    pub fn cue_device(&self) -> Option<&str> {
        self.cue_device.as_deref()
    }

    /// The device the headphone cue really plays through.
    ///
    /// `None` means the cue bus plays through the main output; that is
    /// the case when no cue device was named and when the cue device
    /// could not be opened.
    pub fn active_cue_device(&self) -> Option<&str> {
        self.active_cue_device.as_deref()
    }

    /// True when the engine plays the cue bus through a second stream.
    ///
    /// The second stream exists when the cue device differs from the
    /// device of the main output.
    pub fn has_cue_output(&self) -> bool {
        self.has_cue_output
    }

    /// The warnings of the start of the engine.
    ///
    /// The warnings are not errors: the studio works, but not with the
    /// device the settings asked for.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// One deck, mutably.
    fn deck_mut(&mut self, index: u32) -> Option<&mut DeckState> {
        self.decks.get_mut(index as usize)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The name of a deck for the messages.
fn deck_label(deck: u32) -> &'static str {
    match deck {
        DECK_A => "A",
        DECK_B => "B",
        _ => "?",
    }
}

mod audio_config;
mod auto_gain;
mod background_messages;
mod beat_counter;
mod beatgrid;
mod beatgrid_edit;
mod clone_deck;
mod commands;
mod constructors;
mod content_id;
mod crossfader;
mod engine_status;
mod eq_readout;
mod filter;
mod filter_readout;
mod focus;
mod fx;
mod fx_modulation;
mod handles;
mod harmonic;
mod hot_cue_state;
mod hot_cue_store;
mod hot_cues;
mod key_lock;
mod live;
mod loaded_track;
mod loops;
mod loudness;
mod lyrics;
mod macro_arm;
mod macro_controls;
mod macro_studio;
mod macro_transition;
mod macros;
mod messages;
mod meters;
mod mixer_session;
mod mixer_state;
mod phase_zoom;
mod phrase_store;
mod phrases;
mod pitch;
mod platter_control;
mod preview;
mod quantize;
mod readback;
mod recorder;
mod reopen;
mod sampler;
pub(crate) mod sampler_kit;
mod session;
mod slip;
mod state_debug;
mod stems;
mod sync;
mod tap;
mod telemetry;
mod time_display;
mod trim;
mod types;
mod update;
mod waveform;
mod waveform_store;

// The test modules of the studio live in their own file, so that the
// list of them does not push this module past the limit of 600 lines
// (`CODE-001`).  The `include!` keeps every test module in the `dj`
// namespace: the path of a module is resolved against the file that
// holds the `include!`, and the path of the included file is resolved
// against the root of the crate.
#[cfg(test)]
include!("dj/test_modules.rs");
