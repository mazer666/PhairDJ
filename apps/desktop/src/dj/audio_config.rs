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
//!
//! The headphone cue is a second device (AUDIO-009).  It is optional:
//! when the cue device of the settings is not there or cannot be
//! opened, the cue bus moves back into the main output and the reason
//! is reported.  The application starts in any case.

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

/// The name that stands for "no second device for the headphone cue".
///
/// The cue bus plays through the main output when the settings carry
/// this name or no name at all.
pub const NO_CUE_DEVICE: &str = "none";

/// A named latency preset of the audio engine (AUDIO-004).
///
/// The presets are the three settings a DJ chooses between: the lowest
/// latency the engine offers, the middle ground and the safest one.
///
/// The preset names the buffer size it stands for; the sample rate
/// stays a choice of its own, because a rate is a property of the
/// device and not of the latency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioPreset {
    /// The lowest latency: 64 frames.
    LowLatency,
    /// The middle ground: 128 frames.
    Balanced,
    /// The safest setting on a noisy system: 256 frames.
    Safe,
}

impl AudioPreset {
    /// The buffer size of the preset, in frames.
    pub fn buffer_size(self) -> u32 {
        match self {
            AudioPreset::LowLatency => LOW_LATENCY_BUFFER_SIZE,
            AudioPreset::Balanced => BALANCED_BUFFER_SIZE,
            AudioPreset::Safe => SAFE_BUFFER_SIZE,
        }
    }

    /// The label of the preset in the user interface.
    ///
    /// The label names the buffer size, so the user sees what the
    /// preset means without opening the settings.
    pub fn label(self) -> &'static str {
        match self {
            AudioPreset::LowLatency => "Low Latency (64)",
            AudioPreset::Balanced => "Balanced (128)",
            AudioPreset::Safe => "Safe (256)",
        }
    }

    /// Every preset, in the order the chips are shown.
    pub fn all() -> [AudioPreset; 3] {
        [
            AudioPreset::LowLatency,
            AudioPreset::Balanced,
            AudioPreset::Safe,
        ]
    }

    /// The preset that stands for a buffer size.
    ///
    /// A buffer size that no preset names has no preset: the function
    /// answers `None` instead of pretending that a custom size is one
    /// of the three.
    pub fn for_buffer_size(buffer_size: u32) -> Option<AudioPreset> {
        AudioPreset::all()
            .into_iter()
            .find(|preset| preset.buffer_size() == buffer_size)
    }
}

/// The buffer size of the low latency preset, in frames.
const LOW_LATENCY_BUFFER_SIZE: u32 = 64;

/// The buffer size of the balanced preset, in frames.
const BALANCED_BUFFER_SIZE: u32 = 128;

/// The buffer size of the safe preset, in frames.
const SAFE_BUFFER_SIZE: u32 = 256;

/// The audio configuration of the application.
#[derive(Debug, Clone)]
pub struct AudioConfiguration {
    /// The configuration the engine is created with.
    pub engine: EngineConfig,
    /// The output device the engine should play through.
    ///
    /// `None` means the device of the system.
    pub output_device: Option<String>,
    /// The device the headphone cue should play through.
    ///
    /// `None` means the cue bus plays through the main output.
    pub cue_device: Option<String>,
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
    /// The device the headphone cue plays through.
    ///
    /// `None` means the cue bus plays through the main output.
    pub cue_device: Option<String>,
    /// True when the engine plays the cue bus through a second stream.
    ///
    /// The second stream exists when the cue device differs from the
    /// device of the main output; a cue device that names the output
    /// device itself is played through the output stream.
    pub has_cue_output: bool,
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
            .field("cue_device", &self.cue_device)
            .field("has_cue_output", &self.has_cue_output)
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

/// The cue device the settings name.
///
/// The empty string and the name `none` both mean that the headphone
/// cue plays through the main output; every other name is the device
/// the cue bus should play through.
pub fn configured_cue_device(settings: &Settings) -> Option<String> {
    let name = settings.audio.cue_device.trim();

    if name.is_empty() || name.eq_ignore_ascii_case(NO_CUE_DEVICE) {
        None
    } else {
        Some(name.to_string())
    }
}

/// The values of the settings that decide how the streams are opened.
///
/// The values are the ones the reopening of the streams compares: when
/// one of them changes, the streams have to be opened again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioStreamSettings {
    /// The output device the settings name.
    pub output_device: Option<String>,
    /// The cue device the settings name.
    pub cue_device: Option<String>,
    /// The sample rate the settings name.
    pub sample_rate: u32,
    /// The buffer size the settings name.
    pub buffer_size: u32,
}

/// The audio configuration of the settings that decides whether the
/// streams have to be opened again.
///
/// The function answers the question the settings panel asks when the
/// settings are written: did the user change anything that the running
/// audio streams depend on?
pub fn stream_settings(settings: &Settings) -> AudioStreamSettings {
    AudioStreamSettings {
        output_device: configured_output_device(settings),
        cue_device: configured_cue_device(settings),
        sample_rate: settings.audio.sample_rate,
        buffer_size: settings.audio.buffer_size,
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
        cue_device: configured_cue_device(settings),
        warnings,
    }
}

/// Start the engine of the configuration.
///
/// The engine plays through the output device of the configuration and
/// the headphone cue plays through the cue device of the configuration.
/// A device that is not there any more is not fatal: the device of the
/// system takes over for the output and the cue bus moves back into the
/// main output.  Every fallback is reported, because a stream that plays
/// through another device than the one that was asked for would do the
/// wrong thing silently.
pub fn start_engine(audio: &AudioConfiguration) -> EngineStart {
    let mut warnings: Vec<String> = Vec::new();

    let (output, warning) = resolve_output_device(audio.output_device.as_deref());
    warnings.extend(warning);
    let (cue, warning) = resolve_cue_device(audio.cue_device.as_deref());
    warnings.extend(warning);

    let mut last_error: Option<BridgeError> = None;

    for (attempt_output, attempt_cue) in device_attempts(&output, &cue) {
        match Engine::with_devices(
            audio.engine,
            attempt_output.as_deref(),
            attempt_cue.as_deref(),
        ) {
            Ok(engine) => {
                let has_cue_output = engine.has_cue_output();
                warnings.extend(fallback_warnings(
                    &output,
                    &cue,
                    &attempt_output,
                    &attempt_cue,
                    last_error,
                ));

                return EngineStart {
                    engine: Some(engine),
                    output_device: attempt_output,
                    cue_device: attempt_cue,
                    has_cue_output,
                    warnings,
                    error: None,
                };
            }
            Err(error) => last_error = Some(error),
        }
    }

    EngineStart {
        engine: None,
        output_device: None,
        cue_device: None,
        has_cue_output: false,
        warnings,
        error: Some(format!(
            "The audio engine could not be started ({}).",
            last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "no audio device".to_string())
        )),
    }
}

/// The output device the engine is opened with.
///
/// A device the system does not offer is not fatal: the device of the
/// system takes over and the fallback is reported.
fn resolve_output_device(requested: Option<&str>) -> (Option<String>, Vec<String>) {
    let Some(name) = requested else {
        return (None, Vec::new());
    };

    if device_offered(name) {
        return (Some(name.to_string()), Vec::new());
    }

    (
        None,
        vec![format!(
            "The output device \"{name}\" was not found. The output device of the system is used instead."
        )],
    )
}

/// The cue device the engine is opened with.
///
/// A device the system does not offer is not fatal: the cue bus plays
/// through the main output and the fallback is reported.
fn resolve_cue_device(requested: Option<&str>) -> (Option<String>, Vec<String>) {
    let Some(name) = requested else {
        return (None, Vec::new());
    };

    if device_offered(name) {
        return (Some(name.to_string()), Vec::new());
    }

    (
        None,
        vec![format!(
            "The cue device \"{name}\" was not found. The headphone cue plays through the main output."
        )],
    )
}

/// True when the audio backend offers a device that matches the name.
///
/// The rule is the one of the audio engine: a requested name selects a
/// device whose name contains it (see the module `devices` of
/// `phairdj-audio`).  The check is needed here, because the error of
/// the engine does not say which of the two devices was not found.
fn device_offered(name: &str) -> bool {
    phairdj_audio::list_output_devices()
        .iter()
        .any(|device| device.contains(name))
}

/// The combinations of devices the engine is opened with.
///
/// The combinations are tried in the order of this list: the devices of
/// the settings come first and every further attempt gives up one
/// device.  The output device is given up before the cue device, because
/// the room hears the output.
fn device_attempts(
    output: &Option<String>,
    cue: &Option<String>,
) -> Vec<(Option<String>, Option<String>)> {
    let mut attempts: Vec<(Option<String>, Option<String>)> = Vec::new();

    if output.is_some() {
        attempts.push((output.clone(), cue.clone()));

        if cue.is_some() {
            attempts.push((output.clone(), None));
            attempts.push((None, cue.clone()));
        }
    } else if cue.is_some() {
        attempts.push((None, cue.clone()));
    }

    attempts.push((None, None));
    attempts
}

/// The warnings about the devices that were given up.
///
/// A device that could not be opened costs the user that device and
/// nothing else: the reason is reported, so that the user knows why the
/// sound comes out of another speaker.
fn fallback_warnings(
    requested_output: &Option<String>,
    requested_cue: &Option<String>,
    active_output: &Option<String>,
    active_cue: &Option<String>,
    error: Option<BridgeError>,
) -> Vec<String> {
    let reason = match error {
        Some(error) => format!(" ({error})"),
        None => String::new(),
    };
    let mut warnings = Vec::new();

    if let Some(name) = requested_output {
        if active_output.is_none() {
            warnings.push(format!(
                "The output device \"{name}\" could not be opened{reason}. The output device of the system is used instead."
            ));
        }
    }

    if let Some(name) = requested_cue {
        if active_cue.is_none() {
            warnings.push(format!(
                "The cue device \"{name}\" could not be opened{reason}. The headphone cue plays through the main output."
            ));
        }
    }

    warnings
}
