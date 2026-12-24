// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the beatgrid of a deck.
//!
//! They cover the analysis of a loaded track, the storage of the grid in
//! the library and the manual correction of the tempo.

use std::path::{Path, PathBuf};

use phairdj_audio::TrackAnalysis;
use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, Library, StemsState, Track};

use super::*;

/// The file of the track of the tests.
const TRACK_PATH: &str = "/music/blue-monday.flac";

/// The hash of the content of the track of the tests.
const CONTENT_HASH: &str = "hash-of-blue-monday";

/// A library in a temporary directory with one track in it.
///
/// The library is closed before it is returned: the studio opens the
/// database itself, exactly as the application does.
fn library_with_track(directory: &Path) -> (PathBuf, TrackId) {
    let path = directory.join("library.db");
    let library = Library::open(&path).expect("the library opens");

    let track = Track {
        id: TrackId::new(),
        path: TRACK_PATH.to_string(),
        rel_path: None,
        title: Some("Blue Monday".to_string()),
        artist: Some("Artist".to_string()),
        album: None,
        duration_ms: Some(180_000),
        bpm: None,
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: AnalysisState::Pending,
        stems_state: StemsState::Pending,
        content_hash: Some(CONTENT_HASH.to_string()),
        file_size_bytes: None,
        file_mtime_ms: None,
        notes: None,
    };

    let track_id = library.insert_track(&track).expect("the track is stored");
    (path, track_id)
}

/// A studio that knows the library of the tests.
fn studio_with_library(library_path: &Path, track_id: TrackId) -> DjState {
    let mut state = DjState::without_engine();
    state.set_library_path(library_path.to_path_buf());
    state.deck_mut(DECK_A).unwrap().track_id = Some(track_id);
    state
}

/// The track as the library panel hands it to the studio.
fn loaded(track_id: TrackId) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from(TRACK_PATH),
        title: "Blue Monday".to_string(),
        artist: "Artist".to_string(),
        bpm: None,
        key: None,
        track_id: Some(track_id),
        content_hash: Some(CONTENT_HASH.to_string()),
    }
}

/// The result of an analysis of the track of the tests.
fn analysis() -> TrackAnalysis {
    TrackAnalysis {
        bpm: 124.0,
        first_beat_frame: 4_410,
        sample_rate: 44_100,
        total_frames: 7_000_000,
        reliable: true,
    }
}

#[test]
fn an_analysis_fills_the_deck_and_is_stored_in_the_library() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    let mut state = DjState::without_engine();
    state.set_library_path(library_path.clone());

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: loaded(track_id),
        },
    );

    let _ = update(
        &mut state,
        DjMessage::AnalysisReady {
            deck: DECK_A,
            track_id,
            path: PathBuf::from(TRACK_PATH),
            result: Ok(analysis()),
            key: Some("Am".to_string()),
        },
    );

    let deck = state.deck(DECK_A);
    assert_eq!(deck.bpm, 124.0);
    assert_eq!(deck.first_beat_frame, Some(4_410));
    assert_eq!(deck.sample_rate, 44_100);
    assert!(deck.beatgrid_reliable);
    // The key of the track is the reference of the harmonic filter.
    assert_eq!(deck.key.as_deref(), Some("Am"));

    let library = Library::open(&library_path).expect("the library opens");
    let record = library
        .get_beatgrid(track_id)
        .expect("the grid is read")
        .expect("the grid is stored");
    assert_eq!(record.bpm, 124.0);
    assert_eq!(record.first_beat_frame, 4_410);
    assert!(record.reliable);
    assert!(!record.manual_override);
}

#[test]
fn an_analysis_of_another_track_does_not_change_the_deck() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    let mut state = DjState::without_engine();
    state.set_library_path(library_path);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: loaded(track_id),
        },
    );

    let other = TrackId::new();
    let _ = update(
        &mut state,
        DjMessage::AnalysisReady {
            deck: DECK_A,
            track_id: other,
            path: PathBuf::from("/music/another-track.flac"),
            result: Ok(analysis()),
            key: Some("Db".to_string()),
        },
    );

    assert_eq!(state.deck(DECK_A).bpm, 0.0);
    assert_eq!(state.deck(DECK_A).first_beat_frame, None);
    // The key of another track must not land on the deck.
    assert_eq!(state.deck(DECK_A).key, None);
}

#[test]
fn a_stored_beatgrid_fills_the_deck_without_an_analysis() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    {
        let library = Library::open(&library_path).expect("the library opens");
        library
            .set_beatgrid(&phairdj_library::BeatgridRecord::detected(
                track_id,
                128.0,
                1_000,
                44_100,
                CONTENT_HASH,
            ))
            .expect("the grid is stored");
    }

    let mut state = DjState::without_engine();
    state.set_library_path(library_path);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: loaded(track_id),
        },
    );

    let deck = state.deck(DECK_A);
    assert_eq!(deck.bpm, 128.0);
    assert_eq!(deck.first_beat_frame, Some(1_000));
    assert_eq!(deck.sample_rate, 44_100);
}

#[test]
fn halving_the_tempo_stores_a_manual_override() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    let mut state = studio_with_library(&library_path, track_id);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 128.0;
        deck.first_beat_frame = Some(1_000);
        deck.sample_rate = 44_100;
    }

    let _ = update(&mut state, DjMessage::HalveBpm { deck: DECK_A });

    assert_eq!(state.deck(DECK_A).bpm, 64.0);

    let library = Library::open(&library_path).expect("the library opens");
    let record = library
        .get_beatgrid(track_id)
        .expect("the grid is read")
        .expect("the grid is stored");
    assert_eq!(record.bpm, 64.0);
    assert!(record.manual_override);
}

#[test]
fn doubling_the_tempo_stores_a_manual_override() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    let mut state = studio_with_library(&library_path, track_id);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 128.0;
        deck.sample_rate = 44_100;
    }

    let _ = update(&mut state, DjMessage::DoubleBpm { deck: DECK_A });

    assert_eq!(state.deck(DECK_A).bpm, 256.0);

    let library = Library::open(&library_path).expect("the library opens");
    let record = library
        .get_beatgrid(track_id)
        .expect("the grid is read")
        .expect("the grid is stored");
    assert_eq!(record.bpm, 256.0);
    assert!(record.manual_override);
}

#[test]
fn a_deck_without_a_tempo_says_so() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::HalveBpm { deck: DECK_A });

    assert_eq!(state.deck(DECK_A).bpm, 0.0);
    let notice = state.last_notice().expect("the studio says why");
    assert!(notice.contains("unknown"), "the notice was: {notice}");
}
