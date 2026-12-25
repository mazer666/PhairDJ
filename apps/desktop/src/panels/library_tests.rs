// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/library_tests.rs — the tests of the rows of the library.
//!
//! The library panel and the quick library of the studio show the same
//! tracks; a track that played in this session wears a badge.  The
//! tests check that the rows build with that badge and without it.

use std::path::PathBuf;

use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, StemsState, Track};

use crate::app::{bootstrap_with, update, AppState, BootstrapPaths, Message};
use crate::dj::{DjMessage, LoadedTrack, LoudnessMeasurement, DECK_A};

/// A track of the library.
fn track(title: &str) -> Track {
    Track {
        id: TrackId::new(),
        path: format!("/music/{title}.flac"),
        rel_path: None,
        title: Some(title.to_string()),
        artist: Some("Artist".to_string()),
        album: Some("Album".to_string()),
        duration_ms: Some(180_000),
        bpm: Some(128.0),
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: AnalysisState::Done,
        stems_state: StemsState::Pending,
        content_hash: None,
        file_size_bytes: None,
        file_mtime_ms: None,
        loudness_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
        notes: None,
    }
}

/// A state of the application with one track in the library.
fn state_with_track(track: Track) -> AppState {
    let directory = tempfile::tempdir().expect("the temporary directory exists");

    let mut state = bootstrap_with(&BootstrapPaths {
        settings_file: directory.path().join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.path().join("library.db"),
        cache_root: directory.path().join("cache"),
    });

    state.tracks = vec![track];
    state.recompute_visible();
    state
}

/// Play the track of the library on deck A.
///
/// The deck plays the track of the library, so the studio marks it as
/// played in this session.
fn play_the_track(state: &mut AppState, track: &Track) {
    let _ = update(
        state,
        Message::Dj(DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: PathBuf::from(track.path.clone()),
                title: track.title.clone().unwrap_or_default(),
                artist: track.artist.clone().unwrap_or_default(),
                bpm: track.bpm,
                key: track.key.clone(),
                track_id: Some(track.id),
                content_hash: track.content_hash.clone(),
                loudness: LoudnessMeasurement::none(),
            },
        }),
    );

    let _ = update(state, Message::Dj(DjMessage::TogglePlay { deck: DECK_A }));
}

#[test]
fn the_rows_of_the_library_build_without_a_played_track() {
    let state = state_with_track(track("Played"));

    // The panel builds: the rows carry the columns of the table, the
    // badge of a track that played or no badge at all.
    let _panel = super::library::view(&state);
}

#[test]
fn the_rows_of_the_library_build_with_a_played_track() {
    let track = track("Played");
    let mut state = state_with_track(track.clone());

    play_the_track(&mut state, &track);

    assert!(
        state.dj.is_played(track.id),
        "the track of the playing deck is in the history of the session"
    );

    let _panel = super::library::view(&state);
}

#[test]
fn the_quick_library_of_the_studio_builds_with_a_played_track() {
    let track = track("Played");
    let mut state = state_with_track(track.clone());

    play_the_track(&mut state, &track);

    // The studio builds with the badge of the quick library as well.
    let _studio = super::studio::view(&state);
}

#[test]
fn the_clone_button_of_a_deck_builds_with_and_without_a_track() {
    let track = track("Played");
    let mut state = state_with_track(track.clone());

    // The studio builds with a deck without a track as well: the clone
    // button is there, it is only not alive.
    {
        let _empty = super::studio::view(&state);
    }

    play_the_track(&mut state, &track);

    {
        let _loaded = super::studio::view(&state);
    }
}
