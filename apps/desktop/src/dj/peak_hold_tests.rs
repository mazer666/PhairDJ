// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the held peak of the master output.
//!
//! The meter holds a peak for a moment, so a short transient stays
//! visible in the bar.  The tests cover the state the tick of the studio
//! keeps: the two channels of the master hold their peak apart, a quiet
//! channel never lets the peak of the other one fall, and the studio
//! forgets the levels when the engine is gone.

use std::sync::Arc;

use phairdj_audio::{Engine, EngineConfig, StereoLevels};
use phairdj_core::config::MeterSettings;

use super::meters::{is_clipping, is_limiter_active, limiter_threshold_linear};
use super::*;

/// The settings of the meter, as they are shipped.
fn meter() -> MeterSettings {
    MeterSettings::default()
}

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
// The state of the studio
// ---------------------------------------------------------------------------

#[test]
fn the_studio_holds_the_peak_of_the_master() {
    let mut state = with_master_levels(0.8, 0.2);

    state.refresh_master_peak_hold();

    // Every channel holds the peak of its own channel.
    assert_eq!(state.mixer().master_peak_hold[0], 0.8);
    assert_eq!(state.mixer().master_peak_hold[1], 0.2);
    assert_eq!(state.mixer().master_peak_hold_age[0], 0.0);
    assert_eq!(state.mixer().master_peak_hold_age[1], 0.0);
}

#[test]
fn the_studio_holds_the_peak_of_every_channel_of_the_master() {
    let mut state = with_master_levels(0.85, 0.15);

    state.refresh_master_peak_hold();

    // A peak in the left channel never lifts the marker of the right
    // one: the two channels hold their peak apart.
    assert_eq!(state.mixer().master_peak_hold[0], 0.85);
    assert_eq!(state.mixer().master_peak_hold[1], 0.15);
}

#[test]
fn a_quiet_channel_lets_its_peak_fall_on_its_own() {
    let mut state = with_master_levels(0.85, 0.8);
    state.refresh_master_peak_hold();

    // The left channel falls quiet, the right one keeps its level.
    state.mixer.master_levels = StereoLevels {
        left: 0.05,
        right: 0.8,
    };
    for _ in 0..200 {
        state.refresh_master_peak_hold();
    }

    assert!(
        state.mixer().master_peak_hold[0] < 0.85,
        "the peak of the left channel did not fall: {}",
        state.mixer().master_peak_hold[0]
    );

    // The right channel holds its peak: the quiet left channel never
    // lets the peak of the right channel fall.
    assert_eq!(state.mixer().master_peak_hold[1], 0.8);
}

#[test]
fn a_loud_channel_never_lifts_the_peak_of_the_quiet_one() {
    let mut state = with_master_levels(0.15, 0.15);
    state.refresh_master_peak_hold();

    // A peak in the left channel only.
    state.mixer.master_levels = StereoLevels {
        left: 0.85,
        right: 0.15,
    };
    state.refresh_master_peak_hold();

    assert_eq!(state.mixer().master_peak_hold[0], 0.85);
    assert_eq!(state.mixer().master_peak_hold[1], 0.15);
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

    assert_eq!(state.mixer().master_peak_hold[0], 0.8);
    assert_eq!(state.mixer().master_peak_hold[1], 0.8);
    assert!(state.mixer().master_peak_hold_age[0] > 0.0);
    assert!(state.mixer().master_peak_hold_age[1] > 0.0);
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
        state.mixer().master_peak_hold[0] < 0.8,
        "the peak did not fall: {}",
        state.mixer().master_peak_hold[0]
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
    let mut state = with_master_levels(limiter_threshold_linear(&meter()), 0.2);
    state.refresh_master_peak_hold();

    let peak = state.mixer().master_levels.peak();

    assert!(is_limiter_active(peak, &meter()));
    assert!(!is_clipping(peak, &meter()));
}

#[test]
fn the_studio_reports_a_clipped_master() {
    let mut state = with_master_levels(0.5, 1.05);
    state.refresh_master_peak_hold();

    let peak = state.mixer().master_levels.peak();

    assert!(is_clipping(peak, &meter()));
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
        state.mixer().master_peak_hold[0],
        master.left,
        "the held peak of the left channel does not follow the master"
    );
    assert_eq!(
        state.mixer().master_peak_hold[1],
        master.right,
        "the held peak of the right channel does not follow the master"
    );
}
