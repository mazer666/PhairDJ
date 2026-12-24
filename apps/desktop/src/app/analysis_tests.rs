// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the analysis of the tracks of the library.
//!
//! They cover the tempo in the track list and the queue that analyses
//! the tracks without a tempo.

use std::path::Path;

use phairdj_audio::TrackAnalysis;
use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, Library, StemsState, Track};

use crate::analysis::AnalysisOutput;

use super::*;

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

/// A track for the list.
fn track(title: &str) -> Track {
    Track {
        id: TrackId::new(),
        path: format!("/music/{title}.flac"),
        rel_path: None,
        title: Some(title.to_string()),
        artist: Some("Artist".to_string()),
        album: None,
        duration_ms: Some(180_000),
        bpm: None,
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: AnalysisState::Pending,
        stems_state: StemsState::Pending,
        content_hash: Some(format!("hash-{title}")),
        file_size_bytes: None,
        file_mtime_ms: None,
        notes: None,
    }
}

/// The result of an analysis of a track.
fn analysis() -> TrackAnalysis {
    TrackAnalysis {
        bpm: 124.0,
        first_beat_frame: 4_410,
        sample_rate: 44_100,
        total_frames: 7_000_000,
        reliable: true,
        integrated_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
    }
}

/// The result of an analysis that also found the key of the track.
fn analysis_with_key() -> AnalysisOutput {
    AnalysisOutput {
        analysis: analysis(),
        key: Some("Am".to_string()),
    }
}

#[test]
fn an_analysis_of_a_deck_fills_the_tempo_in_the_list() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let track_id = {
        let library = Library::open(&paths.library_db).expect("the library opens");
        library
            .insert_track(&track("Blue Monday"))
            .expect("the track is stored")
    };

    let mut state = bootstrap_with(&paths);
    assert!(state.visible_tracks[0].bpm.is_none());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::AnalysisReady {
            deck: crate::dj::DECK_A,
            track_id,
            path: std::path::PathBuf::from("/music/Blue Monday.flac"),
            result: Ok(analysis()),
            key: Some("Am".to_string()),
        }),
    );

    assert_eq!(state.visible_tracks[0].bpm, Some(124.0));
    assert_eq!(state.visible_tracks[0].analysis_state, AnalysisState::Done);
}

#[test]
fn the_key_of_an_analysis_reaches_the_library_and_the_list() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let track_id = {
        let library = Library::open(&paths.library_db).expect("the library opens");
        library
            .insert_track(&track("Blue Monday"))
            .expect("the track is stored")
    };

    let mut state = bootstrap_with(&paths);
    assert!(state.visible_tracks[0].key.is_none());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::AnalysisReady {
            deck: crate::dj::DECK_A,
            track_id,
            path: std::path::PathBuf::from("/music/Blue Monday.flac"),
            result: Ok(analysis()),
            key: Some("Am".to_string()),
        }),
    );

    // The key belongs to the track, so it is written into the library…
    let library = Library::open(&paths.library_db).expect("the library opens");
    let stored = library.get_track(track_id).expect("the track is read");
    assert_eq!(stored.key.as_deref(), Some("Am"));

    // …and the list shows it, so that the badge of the Camelot wheel and
    // the harmonic filter know the key.
    assert_eq!(state.visible_tracks[0].key.as_deref(), Some("Am"));
    assert_eq!(
        state
            .tracks
            .iter()
            .find(|track| track.id == track_id)
            .expect("the track is in the list")
            .key
            .as_deref(),
        Some("Am")
    );
}

#[test]
fn a_track_without_a_key_is_analysed_again() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    {
        let library = Library::open(&paths.library_db).expect("the library opens");

        // The tempo is known, the key is not: the track is analysed again.
        let mut with_tempo = track("With tempo");
        with_tempo.bpm = Some(124.0);
        library
            .insert_track(&with_tempo)
            .expect("the track is stored");

        // The key is known, the tempo is not: this one is analysed too.
        let mut with_key = track("With key");
        with_key.key = Some("Am".to_string());
        library
            .insert_track(&with_key)
            .expect("the track is stored");
    }

    let mut state = bootstrap_with(&paths);
    assert_eq!(state.pending_analysis_count(), 2);

    let _ = update(&mut state, Message::AnalysePending);
    assert!(state.analysing);
    // The first track is analysed right away; the second one waits.
    assert_eq!(state.analysis_queue.len(), 1);
}

#[test]
fn the_tracks_without_a_tempo_are_analysed_one_after_the_other() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    {
        let library = Library::open(&paths.library_db).expect("the library opens");
        library
            .insert_track(&track("One"))
            .expect("the track is stored");
        library
            .insert_track(&track("Two"))
            .expect("the track is stored");
    }

    let mut state = bootstrap_with(&paths);
    assert_eq!(state.pending_analysis_count(), 2);

    let _ = update(&mut state, Message::AnalysePending);
    assert!(state.analysing);
    // The first track is analysed right away; the second one waits.
    assert_eq!(state.analysis_queue.len(), 1);

    let waiting = state.analysis_queue[0].clone();
    let _ = update(
        &mut state,
        Message::AnalysisFinished {
            track_id: waiting.track_id,
            path: waiting.path,
            result: Ok(analysis_with_key()),
        },
    );

    let analysed = state
        .tracks
        .iter()
        .find(|track| track.id == waiting.track_id)
        .expect("the track is in the list");
    assert_eq!(analysed.bpm, Some(124.0));
    assert_eq!(analysed.key.as_deref(), Some("Am"));
}
