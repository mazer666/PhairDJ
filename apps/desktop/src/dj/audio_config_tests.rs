// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the audio configuration and of the output device.
//!
//! They cover the three promises the start of the audio engine makes:
//! the device of the settings is used, a device that is not there any
//! more does not stop the application, and the fallback is reported.
//!
//! The same promises hold for the headphone cue (AUDIO-009): the cue
//! device of the settings is used, a cue device that is not there moves
//! the cue bus back into the main output, and the fallback is reported.

use phairdj_audio::list_output_devices;
use phairdj_core::config::Settings;

use super::audio_config::{
    audio_configuration, configured_cue_device, configured_output_device, start_engine,
    AudioPreset, NO_CUE_DEVICE, SUPPORTED_BUFFER_SIZES, SYSTEM_DEFAULT_DEVICE,
};

/// A name no audio backend can offer.
const MISSING_DEVICE: &str = "PhairDJ Device That Does Not Exist";

/// The settings with the given output device.
fn settings_with_device(device: &str) -> Settings {
    let mut settings = Settings::default();
    settings.audio.output_device = device.to_string();
    settings
}

/// The settings with the given cue device.
fn settings_with_cue_device(device: &str) -> Settings {
    let mut settings = Settings::default();
    settings.audio.cue_device = device.to_string();
    settings
}

#[test]
fn the_output_device_of_the_settings_is_read() {
    let settings = settings_with_device("Studio Monitor");

    let audio = audio_configuration(&settings);

    assert_eq!(audio.output_device.as_deref(), Some("Studio Monitor"));
}

#[test]
fn an_empty_output_device_means_the_device_of_the_system() {
    let settings = settings_with_device("");

    let audio = audio_configuration(&settings);

    assert_eq!(audio.output_device, None);
    assert_eq!(configured_output_device(&settings), None);
}

#[test]
fn the_name_of_the_system_device_means_the_device_of_the_system() {
    let settings = settings_with_device(SYSTEM_DEFAULT_DEVICE);

    assert_eq!(configured_output_device(&settings), None);
}

#[test]
fn the_name_of_the_system_device_is_accepted_in_any_spelling() {
    let settings = settings_with_device("Default");

    assert_eq!(configured_output_device(&settings), None);
}

#[test]
fn a_missing_output_device_falls_back_to_the_device_of_the_system() {
    let settings = settings_with_device(MISSING_DEVICE);
    let audio = audio_configuration(&settings);

    let start = start_engine(&audio);

    // The device is not there, so the device of the system takes over.
    assert_eq!(start.output_device, None);
    // The fallback is reported, so the user knows why the sound comes
    // out of another speaker.
    assert!(
        start
            .warnings
            .iter()
            .any(|warning| warning.contains("was not found")),
        "the warnings were: {:?}",
        start.warnings
    );
    assert!(
        start
            .warnings
            .iter()
            .any(|warning| warning.contains(MISSING_DEVICE)),
        "the warnings were: {:?}",
        start.warnings
    );
    // The application starts in any case: the engine has no reason to
    // be missing because a device is not there.
    assert!(start.engine.is_some(), "the engine was: {:?}", start.error);
    assert!(start.error.is_none());
}

#[test]
fn a_configured_device_is_used_when_the_system_offers_it() {
    let devices = list_output_devices();

    let Some(name) = devices.first().cloned() else {
        // The machine has no output device at all.  There is nothing to
        // select then, and the start says that the device is not there.
        let start = start_engine(&audio_configuration(&settings_with_device(MISSING_DEVICE)));

        assert_eq!(start.output_device, None);
        assert!(start
            .warnings
            .iter()
            .any(|warning| warning.contains("was not found")));
        return;
    };

    let settings = settings_with_device(&name);
    let start = start_engine(&audio_configuration(&settings));

    match start.output_device {
        // The device could be opened: the engine plays through it.
        Some(active) => {
            assert_eq!(active, name);
            assert!(
                start.warnings.is_empty(),
                "the warnings were: {:?}",
                start.warnings
            );
        }
        // The device is there but could not be opened, for example
        // because another program holds it.  The device of the system
        // takes over and the reason is reported.
        None => {
            assert!(
                start.warnings.iter().any(|warning| warning.contains(&name)),
                "the warnings were: {:?}",
                start.warnings
            );
        }
    }
}

#[test]
fn the_engine_without_a_device_uses_the_device_of_the_system() {
    let settings = Settings::default();
    let start = start_engine(&audio_configuration(&settings));

    assert_eq!(start.output_device, None);
    assert!(start.warnings.is_empty());
}

#[test]
fn the_cue_device_of_the_settings_is_read() {
    let settings = settings_with_cue_device("Studio Monitor");

    let audio = audio_configuration(&settings);

    assert_eq!(audio.cue_device.as_deref(), Some("Studio Monitor"));
    assert_eq!(
        configured_cue_device(&settings).as_deref(),
        Some("Studio Monitor")
    );
}

#[test]
fn an_empty_cue_device_means_the_main_output() {
    let settings = settings_with_cue_device("");

    let audio = audio_configuration(&settings);

    assert_eq!(audio.cue_device, None);
    assert_eq!(configured_cue_device(&settings), None);
}

#[test]
fn the_name_of_the_main_output_means_the_main_output() {
    let settings = settings_with_cue_device(NO_CUE_DEVICE);

    assert_eq!(configured_cue_device(&settings), None);
}

#[test]
fn a_missing_cue_device_falls_back_to_the_main_output() {
    let settings = settings_with_cue_device(MISSING_DEVICE);
    let audio = audio_configuration(&settings);

    let start = start_engine(&audio);

    // The cue device is not there, so the cue bus plays through the
    // main output.
    assert_eq!(start.cue_device, None);
    assert!(!start.has_cue_output);
    // The fallback is reported, so the user knows why the cue is in
    // the speakers of the room.
    assert!(
        start
            .warnings
            .iter()
            .any(|warning| warning.contains(MISSING_DEVICE)),
        "the warnings were: {:?}",
        start.warnings
    );
    assert!(
        start
            .warnings
            .iter()
            .any(|warning| warning.contains("was not found")),
        "the warnings were: {:?}",
        start.warnings
    );
    // The application starts in any case: the engine has no reason to
    // be missing because a device is not there.
    assert!(start.engine.is_some(), "the engine was: {:?}", start.error);
    assert!(start.error.is_none());
}

#[test]
fn the_engine_without_a_cue_device_has_no_second_stream() {
    let settings = Settings::default();
    let start = start_engine(&audio_configuration(&settings));

    assert_eq!(start.cue_device, None);
    assert!(!start.has_cue_output);
    assert!(start.warnings.is_empty());
}

#[test]
fn a_cue_device_that_is_the_output_device_opens_no_second_stream() {
    let devices = list_output_devices();

    let Some(name) = devices.first().cloned() else {
        // The machine has no output device at all; there is nothing to
        // select then.
        return;
    };

    let mut settings = Settings::default();
    settings.audio.output_device = name.clone();
    settings.audio.cue_device = name.clone();

    let start = start_engine(&audio_configuration(&settings));

    if start.output_device.as_deref() != Some(name.as_str()) {
        // The device could not be opened, so the engine fell back to
        // the device of the system; the fallback is reported.
        assert!(start.warnings.iter().any(|warning| warning.contains(&name)));
        return;
    }

    // The cue bus is played through the output stream: a second stream
    // on the same device would play the cue twice.
    assert_eq!(start.cue_device.as_deref(), Some(name.as_str()));
    assert!(!start.has_cue_output);
}

#[test]
fn a_cue_device_that_differs_from_the_output_device_opens_a_second_stream() {
    let devices = list_output_devices();

    if devices.len() < 2 {
        // The machine offers one device only; a second stream on it
        // would play the cue twice.
        return;
    }

    let output = devices[0].clone();
    let cue = devices[1].clone();

    // One name that contains the other would select the same device.
    if output.contains(&cue) || cue.contains(&output) {
        return;
    }

    let mut settings = Settings::default();
    settings.audio.output_device = output.clone();
    settings.audio.cue_device = cue.clone();

    let start = start_engine(&audio_configuration(&settings));

    if start.output_device.as_deref() != Some(output.as_str()) {
        // The device could not be opened, so the engine fell back to
        // the device of the system; the fallback is reported.
        assert!(start
            .warnings
            .iter()
            .any(|warning| warning.contains(&output)));
        return;
    }

    assert_eq!(start.cue_device.as_deref(), Some(cue.as_str()));
    assert!(start.has_cue_output);
}

// ---------------------------------------------------------------------------
// The latency presets
// ---------------------------------------------------------------------------

#[test]
fn the_latency_presets_map_onto_their_buffer_size() {
    assert_eq!(AudioPreset::LowLatency.buffer_size(), 64);
    assert_eq!(AudioPreset::Balanced.buffer_size(), 128);
    assert_eq!(AudioPreset::Safe.buffer_size(), 256);
}

#[test]
fn the_label_of_a_preset_names_its_buffer_size() {
    assert_eq!(AudioPreset::LowLatency.label(), "Low Latency (64)");
    assert_eq!(AudioPreset::Balanced.label(), "Balanced (128)");
    assert_eq!(AudioPreset::Safe.label(), "Safe (256)");
}

#[test]
fn a_buffer_size_names_its_preset() {
    assert_eq!(
        AudioPreset::for_buffer_size(64),
        Some(AudioPreset::LowLatency)
    );
    assert_eq!(
        AudioPreset::for_buffer_size(128),
        Some(AudioPreset::Balanced)
    );
    assert_eq!(AudioPreset::for_buffer_size(256), Some(AudioPreset::Safe));
}

#[test]
fn a_buffer_size_without_a_preset_has_none() {
    assert_eq!(AudioPreset::for_buffer_size(512), None);
    assert_eq!(AudioPreset::for_buffer_size(0), None);
}

#[test]
fn every_preset_is_a_buffer_size_the_engine_supports() {
    for preset in AudioPreset::all() {
        assert!(
            SUPPORTED_BUFFER_SIZES.contains(&preset.buffer_size()),
            "the preset {} uses a buffer size the engine does not support",
            preset.label()
        );
    }
}

#[test]
fn there_are_three_presets() {
    assert_eq!(AudioPreset::all().len(), 3);
}
