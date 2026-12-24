// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the meter of the master.
//!
//! The meter is the one part of the studio that shows a number the DJ
//! has to trust: the level of the output in dBFS, the peak that was
//! held and the state of the limiter.  The tests cover the arithmetic
//! of the meter and the state the tick of the studio keeps.

use std::sync::Arc;

use phairdj_audio::{Engine, EngineConfig, StereoLevels};

use super::meters::{
    dbfs_to_linear, is_clipping, is_limiter_active, limiter_threshold_linear, linear_to_dbfs,
    meter_fraction, meter_zone, peak_hold_next, MeterZone, LIMITER_THRESHOLD_DBFS,
    METER_FLOOR_DBFS,
};
use super::*;

/// The length of one tick of the studio.
const TICK: f32 = 0.033;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// A studio whose master output reads the given levels.
fn with_master_levels(left: f32, right: f32) -> DjState {
    let mut state = headless();
    state.mixer.master_levels = StereoLevels { left, right };
    state
}

// ---------------------------------------------------------------------------
// The conversion of the levels
// ---------------------------------------------------------------------------

#[test]
fn the_full_scale_reads_zero_decibels() {
    assert_eq!(linear_to_dbfs(1.0), 0.0);
}

#[test]
fn the_half_scale_reads_minus_six_decibels() {
    assert_eq!(linear_to_dbfs(0.5), -6.0);
}

#[test]
fn the_silence_reads_the_floor_of_the_meter() {
    assert_eq!(linear_to_dbfs(0.0), METER_FLOOR_DBFS);
}

#[test]
fn a_level_that_is_not_a_number_reads_the_floor_of_the_meter() {
    assert_eq!(linear_to_dbfs(f32::NAN), METER_FLOOR_DBFS);
    assert_eq!(linear_to_dbfs(f32::INFINITY), METER_FLOOR_DBFS);
    assert_eq!(linear_to_dbfs(f32::NEG_INFINITY), METER_FLOOR_DBFS);
}

#[test]
fn a_level_over_the_full_scale_reads_zero_decibels() {
    assert_eq!(linear_to_dbfs(1.5), 0.0);
}

#[test]
fn a_level_under_the_floor_reads_the_floor_of_the_meter() {
    assert_eq!(linear_to_dbfs(0.0001), METER_FLOOR_DBFS);
}

#[test]
fn the_conversion_back_and_forth_keeps_the_level() {
    for linear in [0.01, 0.25, 0.5, 0.75, 1.0] {
        let decibels = linear_to_dbfs(linear);
        let back = dbfs_to_linear(decibels);

        assert!(
            (back - linear).abs() < 0.005,
            "{linear} became {decibels} dBFS and came back as {back}"
        );
    }
}

// ---------------------------------------------------------------------------
// The scale of the bar
// ---------------------------------------------------------------------------

#[test]
fn the_scale_of_the_bar_is_stretched_in_its_quiet_part() {
    // A signal at -24 dBFS fills half of the bar, a signal at -12 dBFS
    // three quarters of it: the quiet part of the scale is stretched.
    assert_eq!(meter_fraction(-24.0), 0.5);
    assert_eq!(meter_fraction(-12.0), 0.75);
    assert_eq!(meter_fraction(-6.0), 0.9);
    assert_eq!(meter_fraction(0.0), 1.0);
    assert_eq!(meter_fraction(METER_FLOOR_DBFS), 0.0);
}

#[test]
fn the_scale_of_the_bar_stays_inside_the_bar() {
    for decibels in [-120.0, -60.0, -30.0, -3.0, 0.0, 6.0] {
        let fraction = meter_fraction(decibels);

        assert!(
            (0.0..=1.0).contains(&fraction),
            "{decibels} dBFS filled {fraction} of the bar"
        );
    }
}

#[test]
fn the_zone_of_a_level_follows_the_scale() {
    assert_eq!(meter_zone(-30.0), MeterZone::Normal);
    assert_eq!(meter_zone(-12.0), MeterZone::Normal);
    assert_eq!(meter_zone(-9.0), MeterZone::High);
    assert_eq!(meter_zone(-6.0), MeterZone::High);
    assert_eq!(meter_zone(-3.0), MeterZone::Critical);
    assert_eq!(meter_zone(0.0), MeterZone::Critical);
}

// ---------------------------------------------------------------------------
// The limiter
// ---------------------------------------------------------------------------

#[test]
fn the_limiter_is_quiet_below_its_threshold() {
    assert!(!is_limiter_active(0.5));
    assert!(!is_limiter_active(0.9));
    assert!(!is_limiter_active(limiter_threshold_linear() - 0.001));
}

#[test]
fn the_limiter_is_announced_from_its_threshold() {
    assert!(is_limiter_active(limiter_threshold_linear()));
    assert!(is_limiter_active(1.0));
}

#[test]
fn a_level_that_is_not_a_number_never_announces_the_limiter() {
    assert!(!is_limiter_active(f32::NAN));
    assert!(!is_limiter_active(f32::INFINITY));
}

#[test]
fn the_threshold_of_the_limiter_is_the_same_in_decibels() {
    let decibels = linear_to_dbfs(limiter_threshold_linear());

    assert!((decibels - LIMITER_THRESHOLD_DBFS).abs() <= 0.1);
}

#[test]
fn the_output_only_clips_when_it_reaches_the_full_scale() {
    assert!(!is_clipping(0.99));
    assert!(is_clipping(1.0));
    assert!(!is_clipping(f32::NAN));
}

// ---------------------------------------------------------------------------
// The peak hold
// ---------------------------------------------------------------------------

#[test]
fn the_peak_hold_follows_a_louder_signal() {
    let (hold, age) = peak_hold_next(0.2, 0.0, 0.8, TICK);

    assert_eq!(hold, 0.8);
    assert_eq!(age, 0.0);
}

#[test]
fn the_peak_hold_keeps_a_peak_for_a_moment() {
    let (hold, age) = peak_hold_next(0.8, 0.0, 0.1, TICK);

    assert_eq!(hold, 0.8);
    assert_eq!(age, TICK);
}

#[test]
fn the_peak_hold_falls_after_it_has_been_held() {
    // The peak is held for a second; half a second more makes it fall.
    let (hold, age) = peak_hold_next(0.8, 0.0, 0.1, 1.5);

    assert!(hold < 0.8, "the peak did not fall: {hold}");
    assert!(hold > 0.1, "the peak fell below the signal: {hold}");
    assert_eq!(age, 1.5);
}

#[test]
fn the_peak_hold_falls_slower_than_the_level_of_the_engine() {
    // The meter of the engine falls with 20 dB per second; the held peak
    // falls slower, so it outlives the level that produced it.
    let (hold, _) = peak_hold_next(0.8, 0.0, 0.0, 1.5);
    let decibels = linear_to_dbfs(hold);

    assert!(decibels > -12.0, "the peak fell too fast: {decibels} dBFS");
}

#[test]
fn the_peak_hold_never_falls_below_the_signal() {
    let (hold, _) = peak_hold_next(0.8, 5.0, 0.5, 0.5);

    assert_eq!(hold, 0.5);
}

#[test]
fn the_peak_hold_survives_a_level_that_is_not_a_number() {
    let (hold, age) = peak_hold_next(f32::NAN, f32::NAN, f32::NAN, TICK);

    assert!(hold.is_finite());
    assert!(age.is_finite());
}

// ---------------------------------------------------------------------------
// The state of the studio
// ---------------------------------------------------------------------------

#[test]
fn the_studio_holds_the_peak_of_the_master() {
    let mut state = with_master_levels(0.8, 0.2);

    state.refresh_master_peak_hold();

    assert_eq!(state.mixer().master_peak_hold, 0.8);
    assert_eq!(state.mixer().master_peak_hold_age, 0.0);
}

#[test]
fn the_studio_keeps_the_peak_when_the_signal_falls() {
    let mut state = with_master_levels(0.8, 0.8);
    state.refresh_master_peak_hold();

    // The signal falls: the peak is held for a moment before it falls.
    state.mixer.master_levels = StereoLevels {
        left: 0.1,
        right: 0.1,
    };
    state.refresh_master_peak_hold();

    assert_eq!(state.mixer().master_peak_hold, 0.8);
    assert!(state.mixer().master_peak_hold_age > 0.0);
}

#[test]
fn the_studio_lets_the_peak_fall_again() {
    let mut state = with_master_levels(0.8, 0.8);
    state.refresh_master_peak_hold();

    state.mixer.master_levels = StereoLevels {
        left: 0.1,
        right: 0.1,
    };
    for _ in 0..200 {
        state.refresh_master_peak_hold();
    }

    assert!(
        state.mixer().master_peak_hold < 0.8,
        "the peak did not fall: {}",
        state.mixer().master_peak_hold
    );
}

#[test]
fn the_studio_forgets_the_levels_without_an_engine() {
    let mut state = with_master_levels(0.8, 0.8);

    // The engine is gone: the meter falls back to silence.
    state.refresh();

    assert_eq!(state.mixer().master_levels, StereoLevels::SILENT);
}

#[test]
fn the_studio_reports_the_limiter_of_the_master() {
    let mut state = with_master_levels(limiter_threshold_linear(), 0.2);
    state.refresh_master_peak_hold();

    let peak = state.mixer().master_levels.peak();

    assert!(is_limiter_active(peak));
    assert!(!is_clipping(peak));
}

#[test]
fn the_studio_reports_a_clipped_master() {
    let mut state = with_master_levels(0.5, 1.05);
    state.refresh_master_peak_hold();

    let peak = state.mixer().master_levels.peak();

    assert!(is_clipping(peak));
}

#[test]
fn the_studio_reads_the_levels_of_the_master_of_the_engine() {
    // The engine needs an audio device.  On a machine without one the
    // studio must still start; the check below then proves that the
    // degradation is graceful.
    let Ok(engine) = Engine::new(EngineConfig::default()) else {
        let state = headless();
        assert!(!state.is_ready());
        return;
    };

    let engine = Arc::new(engine);
    let mut state = headless();
    state.engine = Some(engine.clone());

    state.refresh();

    let master = engine.master_levels().expect("the levels of the master");

    assert_eq!(state.mixer().master_levels, master);
    assert_eq!(
        state.mixer().master_peak_hold,
        master.peak(),
        "the held peak does not follow the master"
    );
}
