// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the settings of the level meter of the master.
//!
//! The tests cover the shipped defaults, the ranges the loader accepts
//! and the backwards compatibility with a user file that was written
//! before the meter had settings.

use std::path::{Path, PathBuf};

use super::*;
use crate::config::schema::{validate_document, Schema, ValidationMode};
use crate::config::Settings;

/// The schema that ships with the repository.
fn shipped_schema_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/schema.json")
}

/// The violations of a document against the shipped schema.
fn violations(document: &str) -> Vec<String> {
    let schema = Schema::from_path(&shipped_schema_path()).expect("read schema");
    let document: toml::Value = toml::from_str(document).expect("the document is read");

    validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse)
        .into_iter()
        .map(|violation| violation.to_string())
        .collect()
}

#[test]
fn the_shipped_defaults_describe_the_meter_of_the_master() {
    let settings = AudioSettings::default();

    assert_eq!(settings.meter_floor_dbfs, -60.0);
    assert_eq!(settings.limiter_threshold_dbfs, -0.7);
    assert_eq!(settings.peak_hold_seconds, 1.0);
    assert_eq!(settings.clip_latch_seconds, 10.0);
}

#[test]
fn the_settings_carry_the_meter_of_the_user() {
    let mut settings = Settings::default();
    settings.audio.meter_floor_dbfs = -80.0;
    settings.audio.limiter_threshold_dbfs = -3.0;
    settings.audio.peak_hold_seconds = 2.5;
    settings.audio.clip_latch_seconds = 20.0;

    let meter = settings.audio.meter();

    assert_eq!(meter.meter_floor_dbfs, -80.0);
    assert_eq!(meter.limiter_threshold_dbfs, -3.0);
    assert_eq!(meter.peak_hold_seconds, 2.5);
    assert_eq!(meter.clip_latch_seconds, 20.0);
}

#[test]
fn a_user_file_without_the_meter_keeps_the_shipped_defaults() {
    // A user file that was written before the meter had settings must
    // still load: the meter works with the shipped defaults.
    let text = r#"
        [audio]
        sample_rate = 48000
        buffer_size = 256
    "#;

    let settings: Settings = toml::from_str(text).expect("the user file loads");

    assert_eq!(settings.audio.sample_rate, 48_000);
    assert_eq!(settings.audio.buffer_size, 256);

    let meter = settings.audio.meter();

    assert_eq!(meter.meter_floor_dbfs, METER_FLOOR_DBFS_DEFAULT);
    assert_eq!(meter.limiter_threshold_dbfs, LIMITER_THRESHOLD_DBFS_DEFAULT);
    assert_eq!(meter.peak_hold_seconds, PEAK_HOLD_SECONDS_DEFAULT);
    assert_eq!(meter.clip_latch_seconds, CLIP_LATCH_SECONDS_DEFAULT);
}

#[test]
fn a_user_file_with_the_meter_is_read() {
    let text = r#"
        [audio]
        meter_floor_dbfs = -75.0
        limiter_threshold_dbfs = -1.5
        peak_hold_seconds = 2.0
        clip_latch_seconds = 15.0
    "#;

    let settings: Settings = toml::from_str(text).expect("the user file loads");

    assert_eq!(settings.audio.meter_floor_dbfs, -75.0);
    assert_eq!(settings.audio.limiter_threshold_dbfs, -1.5);
    assert_eq!(settings.audio.peak_hold_seconds, 2.0);
    assert_eq!(settings.audio.clip_latch_seconds, 15.0);
}

#[test]
fn a_floor_outside_the_accepted_range_is_limited() {
    assert_eq!(clamp_meter_floor_dbfs(-120.0), METER_FLOOR_DBFS_MIN);
    assert_eq!(clamp_meter_floor_dbfs(-10.0), METER_FLOOR_DBFS_MAX);
    assert_eq!(clamp_meter_floor_dbfs(-45.0), -45.0);
    assert_eq!(clamp_meter_floor_dbfs(f32::NAN), METER_FLOOR_DBFS_DEFAULT);
}

#[test]
fn a_threshold_outside_the_accepted_range_is_limited() {
    assert_eq!(
        clamp_limiter_threshold_dbfs(-20.0),
        LIMITER_THRESHOLD_DBFS_MIN
    );
    assert_eq!(
        clamp_limiter_threshold_dbfs(6.0),
        LIMITER_THRESHOLD_DBFS_MAX
    );
    assert_eq!(clamp_limiter_threshold_dbfs(-1.2), -1.2);
    assert_eq!(
        clamp_limiter_threshold_dbfs(f32::NAN),
        LIMITER_THRESHOLD_DBFS_DEFAULT
    );
}

#[test]
fn a_peak_hold_outside_the_accepted_range_is_limited() {
    assert_eq!(clamp_peak_hold_seconds(0.0), PEAK_HOLD_SECONDS_MIN);
    assert_eq!(clamp_peak_hold_seconds(60.0), PEAK_HOLD_SECONDS_MAX);
    assert_eq!(clamp_peak_hold_seconds(3.0), 3.0);
    assert_eq!(clamp_peak_hold_seconds(f32::NAN), PEAK_HOLD_SECONDS_DEFAULT);
}

#[test]
fn a_clip_latch_outside_the_accepted_range_is_limited() {
    assert_eq!(clamp_clip_latch_seconds(0.0), CLIP_LATCH_SECONDS_MIN);
    assert_eq!(clamp_clip_latch_seconds(120.0), CLIP_LATCH_SECONDS_MAX);
    assert_eq!(clamp_clip_latch_seconds(5.0), 5.0);
    assert_eq!(
        clamp_clip_latch_seconds(f32::NAN),
        CLIP_LATCH_SECONDS_DEFAULT
    );
}

#[test]
fn the_settings_of_the_meter_are_limited_before_they_are_used() {
    let mut settings = Settings::default();
    settings.audio.meter_floor_dbfs = -500.0;
    settings.audio.limiter_threshold_dbfs = 12.0;
    settings.audio.peak_hold_seconds = 0.0;
    settings.audio.clip_latch_seconds = 900.0;

    let meter = settings.audio.meter();

    assert_eq!(meter.meter_floor_dbfs, METER_FLOOR_DBFS_MIN);
    assert_eq!(meter.limiter_threshold_dbfs, LIMITER_THRESHOLD_DBFS_MAX);
    assert_eq!(meter.peak_hold_seconds, PEAK_HOLD_SECONDS_MIN);
    assert_eq!(meter.clip_latch_seconds, CLIP_LATCH_SECONDS_MAX);
}

#[test]
fn the_scale_of_the_meter_names_its_points() {
    assert_eq!(METER_SCALE_LABELS, [0.0, -6.0, -12.0, -24.0]);
    assert_eq!(METER_AMBER_DBFS, -12.0);
    assert_eq!(METER_RED_DBFS, -6.0);
    assert_eq!(CLIP_THRESHOLD_DBFS, 0.0);
}

#[test]
fn the_settings_of_the_meter_survive_a_round_trip_through_toml() {
    let settings = Settings::default();
    let text = toml::to_string(&settings).expect("the settings are written");
    let read: Settings = toml::from_str(&text).expect("the settings are read");

    assert_eq!(read.audio.meter(), settings.audio.meter());
}

#[test]
fn the_shipped_schema_accepts_the_settings_of_the_meter() {
    let document = "[audio]\n\
         meter_floor_dbfs = -80.0\n\
         limiter_threshold_dbfs = -3.0\n\
         peak_hold_seconds = 2.5\n\
         clip_latch_seconds = 20.0\n";

    assert!(violations(document).is_empty());
}

#[test]
fn the_shipped_schema_refuses_a_meter_out_of_range() {
    let document = "[audio]\nclip_latch_seconds = 900.0\n";

    let found = violations(document);

    assert_eq!(found.len(), 1, "unexpected: {found:?}");
    assert!(
        found[0].contains("clip_latch_seconds"),
        "the violation does not name the key: {found:?}"
    );
}

#[test]
fn the_shipped_schema_refuses_a_floor_out_of_range() {
    let document = "[audio]\nmeter_floor_dbfs = -120.0\n";

    let found = violations(document);

    assert_eq!(found.len(), 1, "unexpected: {found:?}");
    assert!(
        found[0].contains("meter_floor_dbfs"),
        "the violation does not name the key: {found:?}"
    );
}
