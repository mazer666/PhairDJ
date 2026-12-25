// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/constructors.rs — the ways a studio comes into being.
//!
//! The constructors live in their own file so that the module of the
//! studio stays readable in one go.  They are the only place where the
//! audio engine is created, so the rules about the start of the engine
//! live in exactly one file:
//!
//!   - the engine plays through the output device of the settings;
//!   - the headphone cue plays through the cue device of the settings;
//!   - a device that is not there is not fatal: the device of the system
//!     takes over for the output and the cue bus moves back into the
//!     main output; the fallback is reported as a warning;
//!   - an engine that cannot be created at all leaves the studio without
//!     sound, never a crash.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use phairdj_audio::{Engine, EngineConfig};

use super::audio_config::{start_engine, AudioConfiguration, EngineStart};
use super::engine_status::EngineStatus;
use super::mixer_state::{MixerState, DEFAULT_CUE_GAIN, DEFAULT_CUE_MIX};
use super::types::DeckState;
use super::{DjState, DECK_A, DECK_B};
use phairdj_core::config::PlatterSettings;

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
        let audio = AudioConfiguration {
            engine: EngineConfig::default(),
            output_device: None,
            cue_device: None,
            warnings: Vec::new(),
        };

        Self::with_audio(
            &audio,
            phairdj_core::config::pitch_range::DEFAULT_PITCH_RANGE_PCT,
        )
    }

    /// Build the studio with the audio configuration of the settings.
    ///
    /// The engine is opened with the sample rate, the buffer size and
    /// the output device of the settings; the decks start with the range
    /// of the tempo fader the settings name.
    pub fn with_audio(audio: &AudioConfiguration, pitch_range_pct: f32) -> Self {
        let start = start_engine(audio);

        Self::with_engine(audio, pitch_range_pct, start)
    }

    /// Build the studio around an engine that is already started.
    fn with_engine(audio: &AudioConfiguration, pitch_range_pct: f32, start: EngineStart) -> Self {
        let config = audio.engine;
        let sample_rate = config.sample_rate;
        let buffer_size = config.buffer_size;

        let (engine, status) = match start.engine {
            Some(engine) => {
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
            None => (
                None,
                EngineStatus::Unavailable(start.error.clone().unwrap_or_else(|| {
                    "The audio engine could not be started (no audio device).".to_string()
                })),
            ),
        };

        Self {
            engine,
            status,
            sample_rate,
            buffer_size,
            output_device: start.output_device,
            // The cue device of the settings and the device the cue bus
            // really plays through.  They differ when a device could not
            // be opened; the warnings say so.
            cue_device: audio.cue_device.clone(),
            active_cue_device: start.cue_device,
            has_cue_output: start.has_cue_output,
            warnings: start.warnings.clone(),
            decks: [
                DeckState::with_pitch_range(DECK_A, pitch_range_pct),
                DeckState::with_pitch_range(DECK_B, pitch_range_pct),
            ],
            // The focus starts on deck A; the DJ moves it during the
            // set.
            focused_deck: super::focus::FOCUS_STARTS_ON_DECK_A,
            // The phrases of a track are read once its beatgrid and
            // its waveform are known (BPM-004).
            phrases: [Vec::new(), Vec::new()],
            // Neither deck waits for a waveform yet.
            waveform_requests: [super::waveform::new_cell(), super::waveform::new_cell()],
            mixer: MixerState::new(),
            platter: PlatterSettings::default(),
            sampler: super::sampler::SamplerState::default(),
            // The kit of the performance sampler is written into the
            // configuration directory of the platform; the application
            // hands the path over.
            sampler_kit_path: None,
            sampler_kit_writable: true,
            sampler_restore_pending: Vec::new(),
            library_path: None,
            dispatched: Vec::new(),
            errors: Vec::new(),
            // A device that was given up is reported in the notice of
            // the studio: the user sees it without opening a panel.
            notice: start.warnings.first().cloned(),
            underruns: 0,
            // The tick of the studio reads the engine; until it does, the
            // studio knows nothing about the state of the engine.
            latest_snapshot: super::readback::EngineSnapshot::absent(),
            // Nothing is previewed until the DJ asks for it.
            previewing_track: None,
            // The macros of the user live in the application-support
            // area; the studio does not touch the disk until the user
            // records or replays a macro.
            macros: super::macros::MacroState::new(),
            // No macro waits for a phrase until the user arms one.
            armed_macro: None,
            // The folder of the lyrics cache is set by the application;
            // the studio alone does not know where the folders of the
            // user are.
            lyrics_cache_dir: None,
            // The folder of the separated stems is set by the
            // application, for the same reason.
            stems_cache_dir: PathBuf::new(),
            // The settings of the separation come from the settings of
            // the user; the studio alone uses the default.
            stems_settings: phairdj_core::StemsSettings::default(),
            // The auto gain works with the shipped defaults until the
            // application hands over the settings of the user.
            auto_gain: phairdj_core::config::AutoGainSettings::default(),
            // The fallback tempo works with the shipped default until
            // the application hands over the settings of the user.
            fallback_bpm: phairdj_core::config::FALLBACK_BPM_DEFAULT,
            // The warning about the end of a track works with the shipped
            // threshold until the application hands over the threshold of
            // the settings of the user.
            ending_soon_seconds: phairdj_core::config::ENDING_SOON_SECONDS_DEFAULT,
            // The ranges of the tempo fader work with the shipped
            // ranges until the application hands over the list of the
            // settings of the user.
            pitch_range_options: phairdj_core::config::PITCH_RANGE_OPTIONS.to_vec(),
            // The master mix recorder is idle, and the folder of the
            // recordings of the user is set by the application.
            recording: super::recorder::RecordingState::default(),
            recordings_dir: None,
            // The phase waveform strip starts at its middle zoom level.
            phase_zoom_factor: crate::phase_waveform::zoom::PHASE_ZOOM_DEFAULT,
            // No track played yet in this session.
            played_tracks: HashSet::new(),
            // No clone waits for a confirmation.
            pending_clone: None,
            // The tick of the studio works with the shipped pace until
            // the application hands over the setting of the user.
            tick_interval: phairdj_core::config::studio_tick_interval(
                phairdj_core::config::STUDIO_TICK_MS_DEFAULT,
            ),
        }
    }

    /// A studio around an engine the caller created.
    ///
    /// The caller owns the engine: the studio uses it and never closes
    /// it.  The engine may run without an audio device, so that the
    /// behaviour of the studio can be checked on a machine that has no
    /// sound card.
    #[allow(dead_code)]
    pub fn around(engine: Engine) -> Self {
        let mut state = Self::without_engine();

        state.status = EngineStatus::Ready;
        state.engine = Some(Arc::new(engine));

        state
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
            output_device: None,
            cue_device: None,
            active_cue_device: None,
            has_cue_output: false,
            warnings: Vec::new(),
            decks: [
                DeckState::with_pitch_range(
                    DECK_A,
                    phairdj_core::config::pitch_range::DEFAULT_PITCH_RANGE_PCT,
                ),
                DeckState::with_pitch_range(
                    DECK_B,
                    phairdj_core::config::pitch_range::DEFAULT_PITCH_RANGE_PCT,
                ),
            ],
            // The focus starts on deck A; the DJ moves it during the
            // set.
            focused_deck: super::focus::FOCUS_STARTS_ON_DECK_A,
            phrases: [Vec::new(), Vec::new()],
            waveform_requests: [super::waveform::new_cell(), super::waveform::new_cell()],
            mixer: MixerState::new(),
            platter: PlatterSettings::default(),
            sampler: super::sampler::SamplerState::default(),
            // The kit of the performance sampler is written into the
            // configuration directory of the platform; the application
            // hands the path over.
            sampler_kit_path: None,
            sampler_kit_writable: true,
            sampler_restore_pending: Vec::new(),
            library_path: None,
            dispatched: Vec::new(),
            errors: Vec::new(),
            notice: None,
            underruns: 0,
            // The tick of the studio reads the engine; until it does, the
            // studio knows nothing about the state of the engine.
            latest_snapshot: super::readback::EngineSnapshot::absent(),
            // Nothing is previewed until the DJ asks for it.
            previewing_track: None,
            macros: super::macros::MacroState::new(),
            // No macro waits for a phrase until the user arms one.
            armed_macro: None,
            lyrics_cache_dir: None,
            stems_cache_dir: PathBuf::new(),
            stems_settings: phairdj_core::StemsSettings::default(),
            // The auto gain works with the shipped defaults until the
            // application hands over the settings of the user.
            auto_gain: phairdj_core::config::AutoGainSettings::default(),
            // The fallback tempo works with the shipped default until
            // the application hands over the settings of the user.
            fallback_bpm: phairdj_core::config::FALLBACK_BPM_DEFAULT,
            // The warning about the end of a track works with the shipped
            // threshold until the application hands over the threshold of
            // the settings of the user.
            ending_soon_seconds: phairdj_core::config::ENDING_SOON_SECONDS_DEFAULT,
            // The ranges of the tempo fader work with the shipped
            // ranges until the application hands over the list of the
            // settings of the user.
            pitch_range_options: phairdj_core::config::PITCH_RANGE_OPTIONS.to_vec(),
            // The master mix recorder is idle, and the folder of the
            // recordings of the user is set by the application.
            recording: super::recorder::RecordingState::default(),
            recordings_dir: None,
            // The phase waveform strip starts at its middle zoom level.
            phase_zoom_factor: crate::phase_waveform::zoom::PHASE_ZOOM_DEFAULT,
            // No track played yet in this session.
            played_tracks: HashSet::new(),
            // No clone waits for a confirmation.
            pending_clone: None,
            // The tick of the studio works with the shipped pace until
            // the application hands over the setting of the user.
            tick_interval: phairdj_core::config::studio_tick_interval(
                phairdj_core::config::STUDIO_TICK_MS_DEFAULT,
            ),
        }
    }
}
