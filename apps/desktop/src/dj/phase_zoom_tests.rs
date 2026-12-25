// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/phase_zoom_tests.rs — the zoom of the phase waveform strip.
//!
//! The tests cover the factor of the studio, the way the messages of
//! the interface reach it and the window of the strip that follows
//! the factor.

use phairdj_core::config::phase_zoom::PHASE_ZOOM_LEVELS;

use super::*;

use crate::phase_waveform::zoom::{zoom_window_seconds, PHASE_ZOOM_DEFAULT};

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

#[test]
fn a_new_studio_shows_the_phase_strip_at_its_middle_zoom_level() {
    let state = headless();

    assert_eq!(state.phase_zoom_factor(), PHASE_ZOOM_DEFAULT);
    assert_eq!(state.phase_zoom_factor(), 1.0);
}

#[test]
fn the_zoom_in_steps_to_the_tighter_level_and_stops_at_the_end() {
    let mut state = headless();

    state.zoom_phase_waveform_in();
    assert_eq!(state.phase_zoom_factor(), 2.0);

    state.zoom_phase_waveform_in();
    assert_eq!(state.phase_zoom_factor(), 4.0);

    // The tightest level is the end of the road.
    state.zoom_phase_waveform_in();
    assert_eq!(state.phase_zoom_factor(), 4.0);
}

#[test]
fn the_zoom_out_steps_to_the_wider_level_and_stops_at_the_end() {
    let mut state = headless();

    state.zoom_phase_waveform_in();
    state.zoom_phase_waveform_in();
    assert_eq!(state.phase_zoom_factor(), 4.0);

    state.zoom_phase_waveform_out();
    assert_eq!(state.phase_zoom_factor(), 2.0);

    state.zoom_phase_waveform_out();
    assert_eq!(state.phase_zoom_factor(), 1.0);

    state.zoom_phase_waveform_out();
    assert_eq!(state.phase_zoom_factor(), 0.5);

    // The widest level is the end of the road.
    state.zoom_phase_waveform_out();
    assert_eq!(state.phase_zoom_factor(), 0.5);
}

#[test]
fn the_messages_of_the_interface_reach_the_zoom_of_the_strip() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::ZoomPhaseWaveformIn);
    assert_eq!(state.phase_zoom_factor(), 2.0);

    let _ = update(&mut state, DjMessage::ZoomPhaseWaveformIn);
    assert_eq!(state.phase_zoom_factor(), 4.0);

    let _ = update(&mut state, DjMessage::ZoomPhaseWaveformOut);
    assert_eq!(state.phase_zoom_factor(), 2.0);
}

#[test]
fn the_zoom_of_the_settings_file_is_taken_over_by_the_studio() {
    let mut state = headless();

    state.set_phase_zoom_factor(2.0);
    assert_eq!(state.phase_zoom_factor(), 2.0);

    // A factor that is not one of the shipped levels is pulled to the
    // nearest one, so the strip and the setting always agree.
    state.set_phase_zoom_factor(3.0);
    assert_eq!(state.phase_zoom_factor(), 2.0);

    state.set_phase_zoom_factor(f32::NAN);
    assert_eq!(state.phase_zoom_factor(), PHASE_ZOOM_DEFAULT);
}

#[test]
fn the_window_of_the_strip_follows_the_zoom_of_the_user() {
    // The window of the strip is the base window of six seconds
    // divided by the factor: a quarter of it at 4x, twice it at 0.5x.
    let base = 6.0;

    assert!((zoom_window_seconds(base, 0.5) - 12.0).abs() < 1e-4);
    assert!((zoom_window_seconds(base, 1.0) - 6.0).abs() < 1e-4);
    assert!((zoom_window_seconds(base, 2.0) - 3.0).abs() < 1e-4);
    assert!((zoom_window_seconds(base, 4.0) - 1.5).abs() < 1e-4);
}

#[test]
fn the_factor_of_the_studio_is_always_one_of_the_shipped_levels() {
    let mut state = headless();

    for _ in 0..8 {
        state.zoom_phase_waveform_in();
        assert!(PHASE_ZOOM_LEVELS.contains(&state.phase_zoom_factor()));
    }

    for _ in 0..8 {
        state.zoom_phase_waveform_out();
        assert!(PHASE_ZOOM_LEVELS.contains(&state.phase_zoom_factor()));
    }
}
