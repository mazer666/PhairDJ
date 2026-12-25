// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the controls of the mixer in the settings.

use super::super::mixer::{
    MIXER_CUE_GAIN_DEFAULT, MIXER_CUE_MIX_DEFAULT, MIXER_MASTER_GAIN_DEFAULT,
};
use super::super::sections::MixerSettings;
use super::*;

#[test]
fn the_defaults_of_the_mixer_are_sensible() {
    let settings = Settings::default();

    assert!(!settings.mixer.cue_split_enabled);
    assert_eq!(settings.mixer.cue_mix, MIXER_CUE_MIX_DEFAULT);
    assert_eq!(settings.mixer.cue_gain, MIXER_CUE_GAIN_DEFAULT);
    assert_eq!(settings.mixer.master_gain, MIXER_MASTER_GAIN_DEFAULT);
}

#[test]
fn the_shipped_defaults_file_carries_the_controls_of_the_mixer() {
    let settings = Settings::load_with_user_file(
        Some(&shipped_defaults_path()),
        Path::new("/nonexistent/user.toml"),
    )
    .expect("the shipped defaults must load");

    assert_eq!(settings.mixer, MixerSettings::default());
}

#[test]
fn a_user_file_overrides_the_controls_of_the_mixer() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = user_file(
        directory.path(),
        "[mixer]\ncue_split_enabled = true\ncue_mix = 0.25\ncue_gain = 0.5\nmaster_gain = 0.8\n",
    );

    let settings = Settings::load_with_user_file(None, &path).expect("the user file must load");

    assert!(settings.mixer.cue_split_enabled);
    assert_eq!(settings.mixer.cue_mix, 0.25);
    assert_eq!(settings.mixer.cue_gain, 0.5);
    assert_eq!(settings.mixer.master_gain, 0.8);
}

#[test]
fn the_controls_of_the_mixer_survive_a_toml_round_trip() {
    let settings = Settings {
        mixer: MixerSettings {
            cue_split_enabled: true,
            cue_mix: 0.4,
            cue_gain: 1.2,
            master_gain: 0.9,
            save_debounce_ms: 500,
        },
        ..Settings::default()
    };

    let text = toml::to_string(&settings).expect("the settings are written");
    let read_back: Settings = toml::from_str(&text).expect("the settings are read");

    assert_eq!(read_back.mixer, settings.mixer);
}

#[test]
fn a_value_outside_the_range_is_pulled_back() {
    let settings = MixerSettings {
        cue_split_enabled: true,
        cue_mix: 4.0,
        cue_gain: -1.0,
        master_gain: 2.0,
        save_debounce_ms: 9000,
    }
    .sanitized();

    assert!(settings.cue_split_enabled);
    assert_eq!(settings.cue_mix, 1.0);
    assert_eq!(settings.cue_gain, 0.0);
    assert_eq!(settings.master_gain, 1.0);
    assert_eq!(settings.save_debounce_ms(), 5000);
}
