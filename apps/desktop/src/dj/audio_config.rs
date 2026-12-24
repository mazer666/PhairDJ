// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/audio_config.rs — the audio configuration of the engine.
//!
//! The audio stream is opened once, when the application starts.  Its
//! configuration comes from the settings of the user: the sample rate
//! and the buffer size are read from `settings.audio` and are never
//! invented by the interface.
//!
//! The lists of the supported values mirror the schema of the settings
//! (`config/schema.json`).  A value the schema allows is used as it is;
//! a value outside of the lists falls back to the default of the engine
//! and is reported as a warning, so the application always starts.

use phairdj_audio::EngineConfig;
use phairdj_core::config::Settings;

/// The sample rates the engine is started with.
pub const SUPPORTED_SAMPLE_RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];

/// The buffer sizes the engine is started with.
pub const SUPPORTED_BUFFER_SIZES: [u32; 5] = [64, 128, 256, 512, 1024];

/// The audio configuration of the application.
#[derive(Debug, Clone)]
pub struct AudioConfiguration {
    /// The configuration the engine is created with.
    pub engine: EngineConfig,
    /// The values of the settings the engine does not support.
    ///
    /// The application starts anyway; the values are reported so that
    /// the user knows that the engine runs with other numbers.
    pub warnings: Vec<String>,
}

/// The audio configuration the settings describe.
///
/// The sample rate and the buffer size of `settings.audio` are used
/// when the engine supports them.  A value the engine does not support
/// falls back to the default of the engine and is reported as a
/// warning.
pub fn audio_configuration(settings: &Settings) -> AudioConfiguration {
    let default = EngineConfig::default();
    let mut warnings = Vec::new();

    let sample_rate = if SUPPORTED_SAMPLE_RATES.contains(&settings.audio.sample_rate) {
        settings.audio.sample_rate
    } else {
        warnings.push(format!(
            "The sample rate {} Hz is not supported by the audio engine; {} Hz is used instead.",
            settings.audio.sample_rate, default.sample_rate
        ));
        default.sample_rate
    };

    let buffer_size = if SUPPORTED_BUFFER_SIZES.contains(&settings.audio.buffer_size) {
        settings.audio.buffer_size
    } else {
        warnings.push(format!(
            "The buffer size of {} frames is not supported by the audio engine; {} frames are used instead.",
            settings.audio.buffer_size, default.buffer_size
        ));
        default.buffer_size
    };

    AudioConfiguration {
        engine: EngineConfig {
            sample_rate,
            buffer_size,
            channel_count: default.channel_count,
        },
        warnings,
    }
}
