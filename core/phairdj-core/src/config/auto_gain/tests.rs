// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the settings of the auto gain.
//!
//! The tests cover the shipped defaults, the presets the user chooses
//! from and the backwards compatibility with a user file that was
//! written before the auto gain existed.

use super::*;
use crate::config::Settings;

#[test]
fn the_shipped_defaults_aim_at_the_club_level() {
    let settings = AudioSettings::default();

    assert!(settings.auto_gain_enabled);
    assert_eq!(settings.auto_gain_target_lufs, -14.0);
    assert_eq!(settings.auto_gain_headroom_dbfs, -1.0);
}

#[test]
fn the_settings_carry_the_auto_gain_of_the_user() {
    let mut settings = Settings::default();
    settings.audio.auto_gain_enabled = false;
    settings.audio.auto_gain_target_lufs = -16.0;
    settings.audio.auto_gain_headroom_dbfs = -3.0;

    let auto_gain = settings.audio.auto_gain();

    assert!(!auto_gain.enabled);
    assert_eq!(auto_gain.target_lufs, -16.0);
    assert_eq!(auto_gain.headroom_dbfs, -3.0);
}

#[test]
fn a_user_file_without_the_auto_gain_keeps_the_shipped_defaults() {
    // A user file that was written before the auto gain existed must
    // still load: the auto gain works with the shipped defaults.
    let text = r#"
        [audio]
        sample_rate = 48000
        buffer_size = 256
    "#;

    let settings: Settings = toml::from_str(text).expect("the user file loads");

    assert_eq!(settings.audio.sample_rate, 48_000);
    assert_eq!(settings.audio.buffer_size, 256);
    assert!(settings.audio.auto_gain_enabled);
    assert_eq!(settings.audio.auto_gain_target_lufs, -14.0);
    assert_eq!(settings.audio.auto_gain_headroom_dbfs, -1.0);
}

#[test]
fn a_user_file_with_the_auto_gain_is_read() {
    let text = r#"
        [audio]
        auto_gain_enabled = false
        auto_gain_target_lufs = -11.0
        auto_gain_headroom_dbfs = -2.0
    "#;

    let settings: Settings = toml::from_str(text).expect("the user file loads");

    assert!(!settings.audio.auto_gain_enabled);
    assert_eq!(settings.audio.auto_gain_target_lufs, -11.0);
    assert_eq!(settings.audio.auto_gain_headroom_dbfs, -2.0);
}

#[test]
fn the_presets_name_the_levels_a_dj_works_with() {
    let labels: Vec<&str> = AUTO_GAIN_PRESETS
        .iter()
        .map(|preset| preset.label)
        .collect();

    assert_eq!(
        labels,
        vec!["-14 LUFS Club", "-16 LUFS Stream", "-11 LUFS Loud"]
    );
    assert_eq!(AUTO_GAIN_PRESETS[0].target_lufs, -14.0);
    assert_eq!(AUTO_GAIN_PRESETS[1].target_lufs, -16.0);
    assert_eq!(AUTO_GAIN_PRESETS[2].target_lufs, -11.0);
}

#[test]
fn the_preset_of_a_target_is_found() {
    assert_eq!(
        preset_for_target(-16.0).map(|preset| preset.label),
        Some("-16 LUFS Stream")
    );
    assert_eq!(preset_for_target(-12.3), None);
}

#[test]
fn a_target_outside_the_accepted_range_is_limited() {
    assert_eq!(clamp_target_lufs(-40.0), AUTO_GAIN_MIN_TARGET_LUFS);
    assert_eq!(clamp_target_lufs(0.0), AUTO_GAIN_MAX_TARGET_LUFS);
    assert_eq!(clamp_target_lufs(-14.0), -14.0);
    assert_eq!(clamp_target_lufs(f32::NAN), AUTO_GAIN_DEFAULT_TARGET_LUFS);
}

#[test]
fn a_headroom_outside_the_accepted_range_is_limited() {
    assert_eq!(clamp_headroom_dbfs(-12.0), AUTO_GAIN_MIN_HEADROOM_DBFS);
    assert_eq!(clamp_headroom_dbfs(3.0), AUTO_GAIN_MAX_HEADROOM_DBFS);
    assert_eq!(clamp_headroom_dbfs(-1.0), -1.0);
    assert_eq!(
        clamp_headroom_dbfs(f32::NAN),
        AUTO_GAIN_DEFAULT_HEADROOM_DBFS
    );
}

#[test]
fn a_measured_loudness_is_labelled_with_its_unit() {
    assert_eq!(loudness_label(Some(-11.4)), "-11.4 LUFS");
    assert_eq!(loudness_label(None), "—");
    assert_eq!(loudness_label(Some(f32::NAN)), "—");
}
