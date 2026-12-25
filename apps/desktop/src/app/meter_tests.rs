// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the level meter of the master in the start-up.
//!
//! The meter works with the settings of the user: the floor of the
//! scale, the threshold of the limiter, the time of the peak hold and
//! the time of the clip latch.  The tests prove that the start-up hands
//! those values to the studio and that a studio without a settings file
//! works with the shipped defaults.

use std::path::Path;

use phairdj_core::config::MeterSettings;

use super::{bootstrap_with, save_settings, settings_apply, update, BootstrapPaths, Message};

/// The paths of a start-up in a temporary directory.
fn temp_paths(directory: &Path) -> BootstrapPaths {
    BootstrapPaths {
        settings_file: directory.join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.join("data").join("library.db"),
        cache_root: directory.join("cache"),
    }
}

#[test]
fn the_studio_starts_with_the_meter_of_the_shipped_defaults() {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    assert_eq!(state.dj.meter_settings(), &MeterSettings::default());
}

#[test]
fn the_studio_takes_the_meter_of_the_settings_of_the_user() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(
        &paths.settings_file,
        "[audio]\n\
         meter_floor_dbfs = -80.0\n\
         limiter_threshold_dbfs = -3.0\n\
         peak_hold_seconds = 2.5\n\
         clip_latch_seconds = 20.0\n",
    )
    .unwrap();

    let state = bootstrap_with(&paths);
    let meter = state.dj.meter_settings();

    assert_eq!(meter.meter_floor_dbfs, -80.0);
    assert_eq!(meter.limiter_threshold_dbfs, -3.0);
    assert_eq!(meter.peak_hold_seconds, 2.5);
    assert_eq!(meter.clip_latch_seconds, 20.0);
}

#[test]
fn a_meter_out_of_range_in_the_settings_of_the_user_is_refused() {
    // The loader validates the user file against the schema: a value
    // outside the accepted range is reported, not silently used.  The
    // studio then starts with the shipped defaults.
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(
        &paths.settings_file,
        "[audio]\nclip_latch_seconds = 900.0\n",
    )
    .unwrap();

    let state = bootstrap_with(&paths);

    assert!(state
        .warnings
        .iter()
        .any(|warning| warning.contains("settings could not be loaded")));
    assert_eq!(state.dj.meter_settings(), &MeterSettings::default());
}

#[test]
fn the_meter_takes_the_saved_settings_over_without_a_restart() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let mut settings = state.settings.clone();
    settings.audio.meter_floor_dbfs = -75.0;
    settings.audio.clip_latch_seconds = 25.0;

    settings_apply::apply_saved_settings(&mut state, settings);

    assert_eq!(state.dj.meter_settings().meter_floor_dbfs, -75.0);
    assert_eq!(state.dj.meter_settings().clip_latch_seconds, 25.0);
}

#[test]
fn the_floor_the_user_chooses_reaches_the_studio_at_once() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::MeterFloorSelected(-48.0));

    assert_eq!(state.settings.audio.meter_floor_dbfs, -48.0);
    assert_eq!(state.dj.meter_settings().meter_floor_dbfs, -48.0);
}

#[test]
fn the_threshold_the_user_chooses_reaches_the_studio_at_once() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::LimiterThresholdSelected(-2.0));

    assert_eq!(state.settings.audio.limiter_threshold_dbfs, -2.0);
    assert_eq!(state.dj.meter_settings().limiter_threshold_dbfs, -2.0);
}

#[test]
fn the_peak_hold_the_user_chooses_reaches_the_studio_at_once() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::PeakHoldSelected(0.5));

    assert_eq!(state.settings.audio.peak_hold_seconds, 0.5);
    assert_eq!(state.dj.meter_settings().peak_hold_seconds, 0.5);
}

#[test]
fn the_clip_latch_the_user_chooses_reaches_the_studio_at_once() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::ClipLatchSelected(20.0));

    assert_eq!(state.settings.audio.clip_latch_seconds, 20.0);
    assert_eq!(state.dj.meter_settings().clip_latch_seconds, 20.0);
}

#[test]
fn a_change_of_the_meter_is_told_to_the_user() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::ClipLatchSelected(5.0));

    let notice = state.settings_notice.clone().unwrap_or_default();

    assert!(notice.contains("Applied live"));
    assert!(notice.contains("5 s"));
}

#[test]
fn the_meter_the_user_chooses_is_written_into_the_settings_file() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let mut state = bootstrap_with(&paths);

    let _ = update(&mut state, Message::MeterFloorSelected(-36.0));
    let _ = update(&mut state, Message::LimiterThresholdSelected(-1.0));
    let _ = update(&mut state, Message::PeakHoldSelected(2.0));
    let _ = update(&mut state, Message::ClipLatchSelected(5.0));

    let mut settings = state.settings.clone();
    settings.library.music_root = state.music_root_input.trim().to_string();
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    save_settings(&settings, &paths.settings_file).unwrap();

    let written = std::fs::read_to_string(&paths.settings_file).unwrap();

    assert!(written.contains("meter_floor_dbfs = -36"));
    assert!(written.contains("limiter_threshold_dbfs = -1"));
    assert!(written.contains("peak_hold_seconds = 2"));
    assert!(written.contains("clip_latch_seconds = 5"));
}
