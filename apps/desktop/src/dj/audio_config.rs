// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/audio_config.rs — the audio configuration of the engine.
//!
//! The audio stream is opened once, when the application starts.  Its
//! configuration comes from the settings of the user: the sample rate,
//! the buffer size and the output device are read from `settings.audio`
//! and are never invented by the interface.
//!
//! The lists of the supported values mirror the schema of the settings
//! (`config/schema.json`).  A value the schema allows is used as it is;
//! a value outside of the lists falls back to the default of the engine
//! and is reported as a warning, so the application always starts.
//!
//! The same rule holds for the output device: a device that is not
//! there any more does not stop the application.  The engine falls back
//! to the device of the system and the fallback is reported, so the user
//! sees why the sound comes out of another speaker.

use phairdj_audio::{BridgeError, Engine, EngineConfig};
use phairdj_core::config::Settings;

/// The sample rates the engine is started with.
pub const SUPPORTED_SAMPLE_RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];

/// The buffer sizes the engine is started with.
pub const SUPPORTED_BUFFER_SIZES: [u32; 5] = [64, 128, 256, 512, 1024];

/// The name that stands for the output device of the system.
///
/// It is the name the settings use when the user does not choose a
/// device; the empty string means the same thing.
pub const SYSTEM_DEFAULT_DEVICE: &str = "default";

/// The audio configuration of the application.
#[derive(Debug, Clone)]
pub struct AudioConfiguration {
    /// The configuration the engine is created with.
    pub engine: EngineConfig,
    /// The output device the engine should play through.
    ///
    /// `None` means the device of the system.
    pub output_device: Option<String>,
    /// The values of the settings the engine does not support.
    ///
    /// The application starts anyway; the values are reported so that
    /// the user knows that the engine runs with other numbers.
    pub warnings: Vec<String>,
}

/// The result of the start of the audio engine.
pub struct EngineStart {
    /// The engine, when it could be started.
    pub engine: Option<Engine>,
    /// The device the engine plays through.
    ///
    /// `None` means the device of the system.  The name is the one the
    /// engine matched, not necessarily the full name of the device of
    /// the system: the native engine selects a device whose name
    /// contains the requested one.
    pub output_device: Option<String>,
    /// The warnings of the start.
    ///
    /// The warnings are not fatal: the application starts in any case.
    pub warnings: Vec<String>,
    /// The reason the engine could not be started at all.
    pub error: Option<String>,
}

impl std::fmt::Debug for EngineStart {
    /// The state without the engine: the engine has no readable state.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EngineStart")
            .field("engine", &self.engine.is_some())
            .field("output_device", &self.output_device)
            .field("warnings", &self.warnings)
            .field("error", &self.error)
            .finish()
    }
}

/// The output device the settings name.
///
/// The empty string and the name `default` both mean the device of the
/// system; every other name is the device the engine should open.
pub fn configured_output_device(settings: &Settings) -> Option<String> {
    let name = settings.audio.output_device.trim();

    if name.is_empty() || name.eq_ignore_ascii_case(SYSTEM_DEFAULT_DEVICE) {
        None
    } else {
        Some(name.to_string())
    }
}

/// The audio configuration the settings describe.
///
/// The sample rate, the buffer size and the output device of
/// `settings.audio` are used when the engine supports them.  A value the
/// engine does not support falls back to the default of the engine and
/// is reported as a warning.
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
        output_device: configured_output_device(settings),
        warnings,
    }
}

/// Start the engine of the configuration.
///
/// The engine plays through the device of the configuration.  A device
/// that is not there any more is not fatal: the engine falls back to
/// the device of the system and the fallback is reported as a warning,
/// so the application always starts.
pub fn start_engine(audio: &AudioConfiguration) -> EngineStart {
    match audio.output_device.as_deref() {
        None => start_default_engine(audio),
        Some(name) => start_named_engine(audio, name),
    }
}

/// Start the engine with the device of the system.
fn start_default_engine(audio: &AudioConfiguration) -> EngineStart {
    match Engine::new(audio.engine) {
        Ok(engine) => EngineStart {
            engine: Some(engine),
            output_device: None,
            warnings: Vec::new(),
            error: None,
        },
        Err(error) => EngineStart {
            engine: None,
            output_device: None,
            warnings: Vec::new(),
            error: Some(format!("The audio engine could not be started ({error}).")),
        },
    }
}

/// Start the engine with a named output device.
///
/// A device that is not there falls back to the device of the system; so
/// does a device that cannot be opened.  In both cases the reason is
/// reported, because an engine that plays through another device than
/// the one that was asked for would do the wrong thing silently.
fn start_named_engine(audio: &AudioConfiguration, name: &str) -> EngineStart {
    match Engine::with_output_device(audio.engine, Some(name)) {
        Ok(engine) => EngineStart {
            engine: Some(engine),
            output_device: Some(name.to_string()),
            warnings: Vec::new(),
            error: None,
        },
        Err(BridgeError::DeviceNotFound) => {
            let mut start = start_default_engine(audio);
            start.warnings.push(format!(
                "The output device \"{name}\" was not found. The output device of the system is used instead."
            ));
            start
        }
        Err(error) => {
            let mut start = start_default_engine(audio);
            start.warnings.push(format!(
                "The output device \"{name}\" could not be opened ({error}). The output device of the system is used instead."
            ));
            start
        }
    }
}
