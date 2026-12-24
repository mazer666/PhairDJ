// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the audio configuration and of the output device.
//!
//! They cover the three promises the start of the audio engine makes:
//! the device of the settings is used, a device that is not there any
//! more does not stop the application, and the fallback is reported.

use phairdj_audio::list_output_devices;
use phairdj_core::config::Settings;

use super::audio_config::{
    audio_configuration, configured_output_device, start_engine, SYSTEM_DEFAULT_DEVICE,
};

/// A name no audio backend can offer.
const MISSING_DEVICE: &str = "PhairDJ Device That Does Not Exist";

/// The settings with the given output device.
fn settings_with_device(device: &str) -> Settings {
    let mut settings = Settings::default();
    settings.audio.output_device = device.to_string();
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
