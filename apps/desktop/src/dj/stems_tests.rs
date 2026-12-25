// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the separated stems of a deck (M5).
//!
//! They cover the four promises the studio makes about the stems:
//!
//!   * the stems of a track that were separated before are found in the
//!     cache and loaded onto the deck right away;
//!   * a finished separation unlocks the stem faders of the deck;
//!   * a separation that finishes after another track was loaded
//!     changes nothing;
//!   * a failed separation leaves a notice behind and no dead faders.

use std::path::{Path, PathBuf};

use phairdj_core::TrackId;
use phairdj_stems::{paths as stem_paths, StemPaths};

use super::background_messages::BackgroundMessage;
use super::stems;
use super::*;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// A studio with a track on deck A.
fn studio_with_track(track_id: TrackId, path: &Path) -> DjState {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: path.to_path_buf(),
                title: "Blue Monday".to_string(),
                artist: "New Order".to_string(),
                bpm: Some(124.0),
                key: None,
                track_id: Some(track_id),
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        },
    );

    state
}

/// The four stem files of a track in a cache folder.
fn write_cached_stems(cache_dir: &Path, key: TrackId) -> StemPaths {
    let paths = stem_paths::stem_paths_for(cache_dir, key);

    std::fs::create_dir_all(paths.vocals.parent().expect("stem folder"))
        .expect("the stem folder is created");
    std::fs::write(&paths.vocals, b"vocals").expect("the vocals stem is written");
    std::fs::write(&paths.drums, b"drums").expect("the drums stem is written");
    std::fs::write(&paths.bass, b"bass").expect("the bass stem is written");
    std::fs::write(&paths.other, b"other").expect("the other stem is written");

    paths
}

// ---------------------------------------------------------------------------
// The cache
// ---------------------------------------------------------------------------

#[test]
fn the_cached_stems_of_a_track_are_found() {
    let folder = tempfile::tempdir().expect("tempdir");
    let key = TrackId::new();

    let paths = write_cached_stems(folder.path(), key);

    let found = stems::cached_stems(folder.path(), key).expect("the stems are in the cache");
    assert_eq!(found.vocals, paths.vocals);
    assert_eq!(found.drums, paths.drums);
    assert_eq!(found.bass, paths.bass);
    assert_eq!(found.other, paths.other);
}

#[test]
fn a_track_without_cached_stems_is_not_found() {
    let folder = tempfile::tempdir().expect("tempdir");

    assert!(stems::cached_stems(folder.path(), TrackId::new()).is_none());
}

#[test]
fn a_cache_with_a_missing_stem_is_no_cache() {
    let folder = tempfile::tempdir().expect("tempdir");
    let key = TrackId::new();

    let paths = write_cached_stems(folder.path(), key);
    std::fs::remove_file(&paths.bass).expect("the bass stem is removed");

    assert!(stems::cached_stems(folder.path(), key).is_none());
}

#[test]
fn the_stems_of_a_loaded_track_are_loaded_from_the_cache() {
    let folder = tempfile::tempdir().expect("tempdir");
    let key = TrackId::new();
    write_cached_stems(folder.path(), key);

    let mut state = studio_with_track(key, Path::new("/music/Blue Monday.flac"));
    state.set_stems_cache_dir(folder.path().to_path_buf());

    // The track is loaded again, now with the cache in place.
    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: PathBuf::from("/music/Blue Monday.flac"),
                title: "Blue Monday".to_string(),
                artist: "New Order".to_string(),
                bpm: Some(124.0),
                key: None,
                track_id: Some(key),
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        },
    );

    let deck = state.deck(DECK_A);
    assert!(deck.has_stems, "the cached stems must be live");
    assert_eq!(deck.mixer_mode, MixerMode::Stems);
    assert!(deck.stems_notice.is_none());
}

// ---------------------------------------------------------------------------
// The result of a separation
// ---------------------------------------------------------------------------

#[test]
fn a_finished_separation_unlocks_the_stem_faders() {
    let key = TrackId::new();
    let path = PathBuf::from("/music/Blue Monday.flac");
    let mut state = studio_with_track(key, &path);

    let folder = tempfile::tempdir().expect("tempdir");
    let paths = write_cached_stems(folder.path(), key);

    let _ = update(
        &mut state,
        DjMessage::Background(BackgroundMessage::StemsReady {
            deck: DECK_A,
            track_id: key,
            path: path.clone(),
            result: Ok(paths),
        }),
    );

    let deck = state.deck(DECK_A);
    assert!(deck.has_stems, "the stem faders must be live");
    assert_eq!(deck.mixer_mode, MixerMode::Stems);
    assert!(!deck.stems_separating);
    assert!(deck.stems_notice.is_none());
}

#[test]
fn a_separation_of_another_track_is_ignored() {
    let key = TrackId::new();
    let path = PathBuf::from("/music/Blue Monday.flac");
    let mut state = studio_with_track(key, &path);

    let folder = tempfile::tempdir().expect("tempdir");
    let paths = write_cached_stems(folder.path(), TrackId::new());

    // The stems belong to another track: the deck keeps its own track.
    let _ = update(
        &mut state,
        DjMessage::Background(BackgroundMessage::StemsReady {
            deck: DECK_A,
            track_id: TrackId::new(),
            path: PathBuf::from("/music/Another Track.flac"),
            result: Ok(paths),
        }),
    );

    let deck = state.deck(DECK_A);
    assert!(!deck.has_stems, "the deck must not claim foreign stems");
    assert_eq!(deck.mixer_mode, MixerMode::Eq);
    assert!(deck.stems_notice.is_none());
}

#[test]
fn a_failed_separation_leaves_a_notice() {
    let key = TrackId::new();
    let path = PathBuf::from("/music/Blue Monday.flac");
    let mut state = studio_with_track(key, &path);

    let _ = update(
        &mut state,
        DjMessage::Background(BackgroundMessage::StemsReady {
            deck: DECK_A,
            track_id: key,
            path: path.clone(),
            result: Err("the model is missing".to_string()),
        }),
    );

    let deck = state.deck(DECK_A);
    assert!(!deck.has_stems, "a failed separation has no stems");
    assert!(!deck.stems_separating);
    let notice = deck
        .stems_notice
        .as_deref()
        .expect("the failure is named on the deck");
    assert!(notice.contains("model"), "{notice}");
}

#[test]
fn a_separation_of_a_track_that_is_not_on_the_deck_is_ignored() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::Background(BackgroundMessage::StemsReady {
            deck: DECK_A,
            track_id: TrackId::new(),
            path: PathBuf::from("/music/Blue Monday.flac"),
            result: Err("the model is missing".to_string()),
        }),
    );

    let deck = state.deck(DECK_A);
    assert!(!deck.has_stems);
    assert!(deck.stems_notice.is_none());
}

// ---------------------------------------------------------------------------
// Starting a separation
// ---------------------------------------------------------------------------

#[test]
fn a_started_separation_marks_the_deck() {
    let key = TrackId::new();
    let path = PathBuf::from("/music/Blue Monday.flac");
    let mut state = studio_with_track(key, &path);

    let job = state
        .prepare_separation(DECK_A)
        .expect("the deck holds a track");

    assert_eq!(job.deck, DECK_A);
    assert_eq!(job.track_id, Some(key));
    assert_eq!(job.path, path);

    let deck = state.deck(DECK_A);
    assert!(deck.stems_separating, "the deck shows the separation");
    assert!(deck.stems_notice.is_none());
}

#[test]
fn a_deck_without_a_track_separates_nothing() {
    let mut state = DjState::without_engine();

    assert!(state.prepare_separation(DECK_A).is_none());
    assert!(!state.deck(DECK_A).stems_separating);
}
