// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the diagnostic report and of the exported dump (DOC-004).
//!
//! They live in their own file so that the file of the application tests
//! stays small and readable; the behaviour they cover is the behaviour of
//! the `report` module of the application.

use super::tests::temp_paths;
use super::*;

use phairdj_core::config::DirectoryPurpose;

#[test]
fn the_diagnostics_panel_knows_every_resolved_path() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let state = bootstrap_with(&paths);
    assert_eq!(state.diagnostics.settings_path, paths.settings_file);
    assert_eq!(state.diagnostics.library_database_path, paths.library_db);
    assert_eq!(state.diagnostics.directories.len(), 3);
    assert!(state
        .diagnostics
        .directories
        .iter()
        .any(|directory| directory.purpose == DirectoryPurpose::Cache));
}

#[test]
fn the_diagnostic_report_names_everything_doc_004_asks_for() {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    let report = crate::app::diagnostic_report(&state);
    let text = report.render();

    for expected in [
        "version:",
        "platform:",
        "audio backend:",
        "inference backend:",
        "configuration",
        "data paths",
        "library",
        "tracks:",
    ] {
        assert!(
            text.contains(expected),
            "the report must contain {expected}: {text}"
        );
    }
}

#[test]
fn the_exported_report_contains_no_track_path_and_no_audio_data() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));
    state.tracks = vec![Track {
        id: phairdj_core::TrackId::new(),
        path: "/music/private/secret-track.wav".to_string(),
        rel_path: None,
        title: Some("Secret".to_string()),
        artist: Some("Nobody".to_string()),
        album: None,
        duration_ms: Some(1000),
        bpm: None,
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: phairdj_library::AnalysisState::Pending,
        stems_state: phairdj_library::StemsState::Pending,
        content_hash: None,
        file_size_bytes: None,
        file_mtime_ms: None,
        loudness_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
        notes: None,
    }];

    let report = crate::app::diagnostic_report(&state);
    let telemetry = state.dj.engine_telemetry_rows();
    let target = directory.path().join("diagnostics");
    let path = crate::app::write_diagnostic_dump(&report, &telemetry, &target)
        .expect("the dump is written");

    let text = std::fs::read_to_string(&path).expect("the dump can be read");
    assert!(
        !text.contains("secret-track.wav"),
        "the report must not contain a track path: {text}"
    );
    assert!(
        !text.contains("/music/private"),
        "the report must not contain the folder of a track: {text}"
    );
    assert!(
        text.contains("version:"),
        "the report must name the version"
    );
}

#[test]
fn the_exported_report_carries_the_live_telemetry_of_the_engine() {
    use crate::dj::EngineSnapshot;
    use phairdj_audio::StereoLevels;

    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The truth of an engine that runs is written by hand: the test needs
    // no audio device to check what a bug report carries.
    let mut snapshot = EngineSnapshot::absent();
    snapshot.engine_present = true;
    snapshot.engine_running = true;
    snapshot.sample_rate = 44_100;
    snapshot.underruns = 3;
    snapshot.master_levels = StereoLevels {
        left: 0.5,
        right: 0.5,
    };
    snapshot.decks[0].position_frames = 44_100;
    snapshot.decks[0].playing = true;
    snapshot.decks[0].loop_region = Some((0, 22_050));
    snapshot.decks[0].slip_enabled = true;
    snapshot.decks[0].slip_frame = 44_100;

    state.dj.sync_from_engine_snapshot(&snapshot);

    let report = crate::app::diagnostic_report(&state);
    let telemetry = state.dj.engine_telemetry_rows();
    let target = directory.path().join("diagnostics");
    let path = crate::app::write_diagnostic_dump(&report, &telemetry, &target)
        .expect("the dump is written");

    let text = std::fs::read_to_string(&path).expect("the dump can be read");

    for expected in [
        "live audio telemetry",
        "Engine: running at 44100 Hz",
        "Underruns: 3",
        "Deck A transport: playing",
        "Deck A loop: 0 – 22050",
        "Deck A slip: on, hidden playhead 44100",
        "Recorder: idle",
    ] {
        assert!(
            text.contains(expected),
            "the report must carry the telemetry of the engine ({expected}): {text}"
        );
    }
}

#[test]
fn the_report_carries_every_row_of_the_telemetry() {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    let report = crate::app::diagnostic_report(&state);
    let telemetry = state.dj.engine_telemetry_rows();
    let text = super::report::render_report(&report, &telemetry);

    for (label, value) in &telemetry {
        assert!(
            text.contains(&format!("{label}: {value}")),
            "the report must carry the row {label}: {value}"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_exported_report_is_readable_by_the_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));
    let report = crate::app::diagnostic_report(&state);
    let telemetry = state.dj.engine_telemetry_rows();
    let target = directory.path().join("diagnostics");
    let path = crate::app::write_diagnostic_dump(&report, &telemetry, &target)
        .expect("the dump is written");

    let mode = std::fs::metadata(&path)
        .expect("the dump exists")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        mode, 0o600,
        "the dump must not be readable by other accounts"
    );
}
