// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/telemetry_tests.rs — the tests of the live telemetry of the engine.
//!
//! The telemetry is what a bug report carries: the state of the engine
//! next to the state of the studio.  The tests write the truth of an
//! engine by hand and check that the rows say what the engine said — and
//! that a studio without an engine says so instead of inventing a state.

use phairdj_audio::StereoLevels;

use super::readback::{DeckTelemetry, EngineSnapshot};
use super::*;

/// The sample rate the tests of the telemetry use.
const RATE: u32 = 44_100;

/// The value of a row of the telemetry.
fn value_of(rows: &[(String, String)], label: &str) -> String {
    rows.iter()
        .find(|(name, _)| name == label)
        .map(|(_, value)| value.clone())
        .unwrap_or_else(|| panic!("the telemetry must name the row {label}"))
}

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// The truth of an engine that runs.
fn running() -> EngineSnapshot {
    let mut snapshot = EngineSnapshot::absent();

    snapshot.engine_present = true;
    snapshot.engine_running = true;
    snapshot.sample_rate = RATE;

    snapshot
}

/// The truth of one deck of the snapshot.
fn deck(
    position_frames: u64,
    playing: bool,
    levels: StereoLevels,
    loop_region: Option<(u64, u64)>,
    slip_enabled: bool,
    slip_frame: u64,
) -> DeckTelemetry {
    DeckTelemetry {
        position_frames,
        playing,
        levels,
        loop_region,
        slip_enabled,
        slip_frame,
        mixer: None,
        jog_bend: 1.0,
        vinyl_braking: false,
    }
}

// ---------------------------------------------------------------------------
// The engine
// ---------------------------------------------------------------------------

#[test]
fn a_studio_without_an_engine_says_that_the_engine_is_not_there() {
    let mut state = headless();

    state.sync_from_engine_snapshot(&EngineSnapshot::absent());

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Engine"), "not present");
}

#[test]
fn the_telemetry_names_the_status_and_the_rate_of_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.engine_running = false;

    state.sync_from_engine_snapshot(&snapshot);

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Engine"), "present, not running");

    state.sync_from_engine_snapshot(&running());

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Engine"), "running at 44100 Hz");
}

#[test]
fn the_telemetry_names_the_underruns_of_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.underruns = 7;

    state.sync_from_engine_snapshot(&snapshot);

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Underruns"), "7");
}

// ---------------------------------------------------------------------------
// The master
// ---------------------------------------------------------------------------

#[test]
fn the_telemetry_names_the_peak_and_the_clips_of_the_master() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.master_levels = StereoLevels {
        left: 0.5,
        right: 0.25,
    };

    state.sync_from_engine_snapshot(&snapshot);
    state.mixer.clip_events = [2, 0];

    let rows = state.engine_telemetry_rows();

    let peak = value_of(&rows, "Master peak L/R");
    assert!(
        peak.contains("dBFS"),
        "the peak of the master is named in dBFS, got {peak}"
    );
    assert_eq!(value_of(&rows, "Master clips L/R"), "2 / 0");
}

// ---------------------------------------------------------------------------
// The decks
// ---------------------------------------------------------------------------

#[test]
fn the_telemetry_names_the_transport_the_playhead_and_the_loop_of_a_deck() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        RATE as u64 * 12,
        true,
        StereoLevels::SILENT,
        Some((RATE as u64, RATE as u64 * 2)),
        false,
        0,
    );

    state.sync_from_engine_snapshot(&snapshot);

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Deck A transport"), "playing");
    assert_eq!(
        value_of(&rows, "Deck A playhead"),
        "529200 frames (12.00 s)"
    );
    assert_eq!(value_of(&rows, "Deck A loop"), "44100 – 88200");
}

#[test]
fn a_deck_without_a_loop_and_without_the_slip_mode_says_so() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[1] = deck(0, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Deck B transport"), "stopped");
    assert_eq!(value_of(&rows, "Deck B loop"), "none");
    assert_eq!(value_of(&rows, "Deck B slip"), "off");
}

#[test]
fn the_telemetry_names_the_hidden_playhead_of_the_slip_mode() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        RATE as u64,
        true,
        StereoLevels::SILENT,
        None,
        true,
        RATE as u64 * 31,
    );

    state.sync_from_engine_snapshot(&snapshot);

    let rows = state.engine_telemetry_rows();

    assert_eq!(
        value_of(&rows, "Deck A slip"),
        "on, hidden playhead 1367100"
    );
}

#[test]
fn the_telemetry_names_the_clips_of_every_deck() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        0,
        true,
        StereoLevels { left: 1.05, right: 0.1 },
        None,
        false,
        0,
    );

    state.sync_from_engine_snapshot(&snapshot);

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Deck A clips L/R"), "1 / 0");
    assert_eq!(value_of(&rows, "Deck B clips L/R"), "0 / 0");
}

// ---------------------------------------------------------------------------
// The recorder and the sampler
// ---------------------------------------------------------------------------

#[test]
fn the_telemetry_names_the_recorder_and_its_time() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.recording_active = true;
    snapshot.recorded_frames = u64::from(RATE) * 75;

    state.sync_from_engine_snapshot(&snapshot);

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Recorder"), "recording, 01:15");
}

#[test]
fn the_telemetry_names_the_pads_of_the_sampler_that_sound() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.sample_playing[0] = true;
    snapshot.sample_playing[2] = true;

    state.sync_from_engine_snapshot(&snapshot);

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Sampler"), "2 pad(s) sounding");
}

#[test]
fn a_silent_studio_names_a_silent_sampler() {
    let mut state = headless();

    state.sync_from_engine_snapshot(&running());

    let rows = state.engine_telemetry_rows();

    assert_eq!(value_of(&rows, "Sampler"), "silent");
    assert_eq!(value_of(&rows, "Recorder"), "idle");
}
