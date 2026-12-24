// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the beatgrid of a deck.
//!
//! They cover the analysis of a loaded track, the storage of the grid in
//! the library and the manual correction of the tempo.

use std::path::PathBuf;

use phairdj_audio::TrackAnalysis;
use phairdj_core::TrackId;
use phairdj_library::Library;

use super::test_support::{library_with_track, studio_with_library, CONTENT_HASH, TRACK_PATH};
use super::*;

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
        loudness: LoudnessMeasurement::none(),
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
        integrated_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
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

// ---------------------------------------------------------------------------
// The nudge of the beatgrid
// ---------------------------------------------------------------------------

/// A studio with a beatgrid on deck A.
///
/// The grid lies at the frame 44_100, which is one second after the
/// start of the track in the rate of the grid.
fn studio_with_a_grid() -> DjState {
    let mut state = DjState::without_engine();

    let deck = state.deck_mut(DECK_A).unwrap();
    deck.bpm = 128.0;
    deck.first_beat_frame = Some(44_100);
    deck.sample_rate = 44_100;

    state
}

#[test]
fn nudging_the_beatgrid_forward_moves_the_first_beat_later() {
    let mut state = studio_with_a_grid();

    let _ = update(
        &mut state,
        DjMessage::NudgeBeatgrid {
            deck: DECK_A as usize,
            delta_ms: 10.0,
        },
    );

    // Ten milliseconds at 44 100 frames per second are 441 frames.
    assert_eq!(state.deck(DECK_A).first_beat_frame, Some(44_541));
}

#[test]
fn nudging_the_beatgrid_backward_moves_the_first_beat_earlier() {
    let mut state = studio_with_a_grid();

    let _ = update(
        &mut state,
        DjMessage::NudgeBeatgrid {
            deck: DECK_A as usize,
            delta_ms: -10.0,
        },
    );

    assert_eq!(state.deck(DECK_A).first_beat_frame, Some(43_659));
}

#[test]
fn the_first_beat_never_falls_behind_the_start_of_the_track() {
    let mut state = studio_with_a_grid();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.first_beat_frame = Some(100);
    }

    let _ = update(
        &mut state,
        DjMessage::NudgeBeatgrid {
            deck: DECK_A as usize,
            delta_ms: -10.0,
        },
    );

    assert_eq!(state.deck(DECK_A).first_beat_frame, Some(0));
}

#[test]
fn a_nudged_beatgrid_is_stored_as_a_manual_override() {
    let directory = tempfile::tempdir().unwrap();
    let (library_path, track_id) = library_with_track(directory.path());

    let mut state = studio_with_library(&library_path, track_id);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 128.0;
        deck.first_beat_frame = Some(44_100);
        deck.sample_rate = 44_100;
    }

    let _ = update(
        &mut state,
        DjMessage::NudgeBeatgrid {
            deck: DECK_A as usize,
            delta_ms: 10.0,
        },
    );

    let library = Library::open(&library_path).expect("the library opens");
    let record = library
        .get_beatgrid(track_id)
        .expect("the grid is read")
        .expect("the grid is stored");
    assert_eq!(record.first_beat_frame, 44_541);
    assert_eq!(record.bpm, 128.0);
    assert!(record.manual_override);
}

#[test]
fn a_deck_without_a_beatgrid_says_so() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::NudgeBeatgrid {
            deck: DECK_A as usize,
            delta_ms: 10.0,
        },
    );

    assert_eq!(state.deck(DECK_A).first_beat_frame, None);
    let notice = state.last_notice().expect("the studio says why");
    assert!(notice.contains("not known"), "the notice was: {notice}");
}
