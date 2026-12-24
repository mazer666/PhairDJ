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
//!   - a device that is not there is not fatal: the device of the system
//!     takes over and the fallback is reported as a warning;
//!   - an engine that cannot be created at all leaves the studio without
//!     sound, never a crash.

use std::sync::Arc;

use phairdj_audio::EngineConfig;

use super::audio_config::{start_engine, AudioConfiguration, EngineStart};
use super::types::{DeckState, EngineStatus, MixerState, DEFAULT_CUE_GAIN, DEFAULT_CUE_MIX};
use super::{DjState, DECK_A, DECK_B};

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
            warnings: Vec::new(),
        };

        Self::with_audio(&audio, super::types::DEFAULT_PITCH_RANGE_PCT)
    }

    /// Build the studio with the audio configuration of the settings.
    ///
    /// The engine is opened with the sample rate, the buffer size and
    /// the output device of the settings; the decks start with the range
    /// of the tempo fader the settings name.
    pub fn with_audio(audio: &AudioConfiguration, pitch_range_pct: f32) -> Self {
        let start = start_engine(audio);

        Self::with_engine(audio.engine, pitch_range_pct, start)
    }

    /// Build the studio around an engine that is already started.
    fn with_engine(config: EngineConfig, pitch_range_pct: f32, start: EngineStart) -> Self {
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
            warnings: start.warnings,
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
            output_device: None,
            warnings: Vec::new(),
            decks: [
                DeckState::with_pitch_range(DECK_A, super::types::DEFAULT_PITCH_RANGE_PCT),
                DeckState::with_pitch_range(DECK_B, super::types::DEFAULT_PITCH_RANGE_PCT),
            ],
            mixer: MixerState::new(),
            library_path: None,
            dispatched: Vec::new(),
            errors: Vec::new(),
            notice: None,
            underruns: 0,
        }
    }
}
