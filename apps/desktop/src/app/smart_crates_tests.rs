// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the smart crates of the window.
//!
//! They cover the promises of the panel: choosing a crate filters the
//! list, the crate works together with the harmonic filter, a crate can
//! be saved and deleted, and the list is sorted by the columns of its
//! head.

use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, SmartCrate, SmartCrateFilter, StemsState, Track};

use super::*;
use crate::app::io::{delete_smart_crate, save_smart_crate};
use crate::dj::{DjMessage, LoadedTrack, LoudnessMeasurement, DECK_A};
use crate::model::SortKey;

/// A track with the given title, tempo, key and loudness.
fn track(title: &str, bpm: Option<f32>, key: Option<&str>, loudness: Option<f32>) -> Track {
    Track {
        id: TrackId::new(),
        path: format!("/music/{title}.flac"),
        rel_path: None,
        title: Some(title.to_string()),
        artist: Some("Artist".to_string()),
        album: Some("Album".to_string()),
        duration_ms: Some(180_000),
        bpm,
        key: key.map(str::to_string),
        imported_at: 0,
        analyzed_at: None,
        analysis_state: AnalysisState::Done,
        stems_state: StemsState::Pending,
        content_hash: None,
        file_size_bytes: None,
        file_mtime_ms: None,
        loudness_lufs: loudness,
        peak_dbfs: None,
        true_peak_dbfs: None,
        notes: None,
    }
}

/// A state with the given tracks and a library of its own.
///
/// The directory of the library is returned with the state: a test that
/// writes a crate needs the database to still be there.
fn state_with(tracks: Vec<Track>) -> (tempfile::TempDir, AppState) {
    let directory = tempfile::tempdir().expect("the temporary directory exists");

    let mut state = bootstrap_with(&BootstrapPaths {
        settings_file: directory.path().join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.path().join("library.db"),
        cache_root: directory.path().join("cache"),
    });

    state.tracks = tracks;
    state.recompute_visible();
    (directory, state)
}

/// The titles of the visible tracks.
fn visible_titles(state: &AppState) -> Vec<String> {
    state
        .visible_tracks
        .iter()
        .map(|track| track.title.clone().unwrap_or_default())
        .collect()
}

/// A crate of the user with a tempo range.
fn crate_with_tempo(id: i64, name: &str, min: f32, max: f32) -> SmartCrate {
    SmartCrate {
        id,
        name: name.to_string(),
        filter: SmartCrateFilter::bpm_range(min, max),
        is_default: false,
        created_at: 0,
    }
}

/// Load a track with the given key onto deck A.
fn load_onto_deck_a(state: &mut AppState, key: &str) {
    let _ = update(
        state,
        Message::Dj(DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: PathBuf::from("/music/deck.flac"),
                title: "Deck".to_string(),
                artist: "Artist".to_string(),
                bpm: Some(128.0),
                key: Some(key.to_string()),
                track_id: None,
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        }),
    );
}

#[test]
fn choosing_a_crate_filters_the_visible_tracks() {
    let (_directory, mut state) = state_with(vec![
        track("Slow", Some(100.0), None, None),
        track("Middle", Some(126.0), None, None),
        track("Fast", Some(140.0), None, None),
    ]);
    state.smart_crates = vec![crate_with_tempo(1, "Peak", 120.0, 132.0)];

    let _ = update(&mut state, Message::SelectSmartCrate(Some(1)));

    assert_eq!(visible_titles(&state), vec!["Middle".to_string()]);
}

#[test]
fn choosing_all_tracks_shows_every_track_again() {
    let (_directory, mut state) = state_with(vec![
        track("Slow", Some(100.0), None, None),
        track("Middle", Some(126.0), None, None),
    ]);
    state.smart_crates = vec![crate_with_tempo(1, "Peak", 120.0, 132.0)];

    let _ = update(&mut state, Message::SelectSmartCrate(Some(1)));
    assert_eq!(visible_titles(&state).len(), 1);

    let _ = update(&mut state, Message::SelectSmartCrate(None));
    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn a_crate_keeps_the_filters_of_the_panel() {
    let (_directory, mut state) = state_with(vec![track("Only", Some(126.0), None, None)]);
    state.smart_crates = vec![crate_with_tempo(1, "Peak", 120.0, 132.0)];
    let _ = update(&mut state, Message::BpmMinChanged("100".to_string()));

    let _ = update(&mut state, Message::SelectSmartCrate(Some(1)));

    // The crate filters on top of the filters of the panel; it does not
    // replace them.
    assert_eq!(state.bpm_min_input, "100");
    assert_eq!(visible_titles(&state), vec!["Only".to_string()]);
}

#[test]
fn the_tempo_bounds_filter_the_visible_tracks() {
    let (_directory, mut state) = state_with(vec![
        track("Slow", Some(100.0), None, None),
        track("Middle", Some(126.0), None, None),
        track("Fast", Some(140.0), None, None),
    ]);

    let _ = update(&mut state, Message::BpmMinChanged("120".to_string()));
    let _ = update(&mut state, Message::BpmMaxChanged("132".to_string()));

    assert_eq!(visible_titles(&state), vec!["Middle".to_string()]);
}

#[test]
fn a_bound_that_is_not_a_number_shows_every_track() {
    let (_directory, mut state) = state_with(vec![
        track("Slow", Some(100.0), None, None),
        track("Middle", Some(126.0), None, None),
    ]);

    let _ = update(&mut state, Message::BpmMinChanged("abc".to_string()));

    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn a_crate_and_the_harmonic_filter_work_together() {
    let (_directory, mut state) = state_with(vec![
        track("Fits", Some(126.0), Some("Am"), None),
        track("OtherKey", Some(126.0), Some("Db"), None),
        track("OtherTempo", Some(100.0), Some("Am"), None),
    ]);
    state.smart_crates = vec![crate_with_tempo(1, "Peak", 120.0, 132.0)];
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::SelectSmartCrate(Some(1)));
    let _ = update(&mut state, Message::ToggleHarmonicFilter);

    // The track fits to the deck, but it is too slow for the crate.
    assert_eq!(visible_titles(&state), vec!["Fits".to_string()]);
}

#[test]
fn a_saved_crate_is_read_back_from_the_library() {
    let (_directory, mut state) = state_with(vec![track("Only", Some(126.0), None, None)]);
    let filter = SmartCrateFilter::bpm_range(120.0, 132.0);

    // The write goes through the library of the user; the crates are
    // read again afterwards, exactly as the window does it.
    let crates =
        save_smart_crate(&state.library_path, "Peak", &filter).expect("the crate is saved");
    let _ = update(&mut state, Message::SmartCratesLoaded(Ok(crates)));

    let saved = state
        .smart_crates
        .iter()
        .find(|value| value.name == "Peak")
        .expect("the crate is in the list");
    assert_eq!(saved.filter.bpm_min, Some(120.0));
    assert_eq!(saved.filter.bpm_max, Some(132.0));
}

#[test]
fn a_deleted_crate_is_gone_after_it_was_read_again() {
    let (_directory, mut state) = state_with(vec![track("Only", Some(126.0), None, None)]);
    let filter = SmartCrateFilter::bpm_range(120.0, 132.0);

    let crates =
        save_smart_crate(&state.library_path, "Peak", &filter).expect("the crate is saved");
    let _ = update(&mut state, Message::SmartCratesLoaded(Ok(crates)));

    let id = state
        .smart_crates
        .iter()
        .find(|value| value.name == "Peak")
        .expect("the crate is there")
        .id;

    let crates = delete_smart_crate(&state.library_path, id).expect("the crate is deleted");
    let _ = update(&mut state, Message::SmartCratesLoaded(Ok(crates)));

    assert!(!state.smart_crates.iter().any(|value| value.name == "Peak"));
}

#[test]
fn a_crate_that_was_deleted_is_not_selected_anymore() {
    let (_directory, mut state) = state_with(vec![track("Only", Some(126.0), None, None)]);
    state.smart_crates = vec![crate_with_tempo(1, "Peak", 120.0, 132.0)];
    let _ = update(&mut state, Message::SelectSmartCrate(Some(1)));
    assert_eq!(state.selected_smart_crate, Some(1));

    let _ = update(&mut state, Message::SmartCratesLoaded(Ok(Vec::new())));

    assert_eq!(state.selected_smart_crate, None);
}

#[test]
fn the_list_is_sorted_by_the_tempo() {
    let (_directory, mut state) = state_with(vec![
        track("Slow", Some(100.0), None, None),
        track("Fast", Some(140.0), None, None),
        track("Middle", Some(126.0), None, None),
    ]);

    let _ = update(&mut state, Message::SortBy(SortKey::Bpm));

    assert_eq!(
        visible_titles(&state),
        vec!["Slow".to_string(), "Middle".to_string(), "Fast".to_string()]
    );
}

#[test]
fn the_list_is_sorted_by_the_loudness() {
    let (_directory, mut state) = state_with(vec![
        track("Quiet", Some(126.0), None, Some(-14.0)),
        track("Loud", Some(126.0), None, Some(-4.0)),
        track("Middle", Some(126.0), None, Some(-9.0)),
    ]);

    let _ = update(&mut state, Message::SortBy(SortKey::Loudness));

    assert_eq!(
        visible_titles(&state),
        vec![
            "Quiet".to_string(),
            "Middle".to_string(),
            "Loud".to_string()
        ]
    );
}

#[test]
fn the_list_is_sorted_by_the_title() {
    let (_directory, mut state) = state_with(vec![
        track("Gamma", Some(126.0), None, None),
        track("Alpha", Some(126.0), None, None),
        track("Beta", Some(126.0), None, None),
    ]);

    let _ = update(&mut state, Message::SortBy(SortKey::Title));

    assert_eq!(
        visible_titles(&state),
        vec!["Alpha".to_string(), "Beta".to_string(), "Gamma".to_string()]
    );
}

#[test]
fn the_list_is_sorted_by_the_key_of_the_wheel() {
    let (_directory, mut state) = state_with(vec![
        track("Major", Some(126.0), Some("C"), None),
        track("Minor", Some(126.0), Some("Am"), None),
        track("Unknown", Some(126.0), None, None),
    ]);

    let _ = update(&mut state, Message::SortBy(SortKey::Key));

    // The hour of "Am" is eight, the hour of "C" is eight as well; the
    // minor key comes first.  A track without a key comes last.
    assert_eq!(
        visible_titles(&state),
        vec![
            "Minor".to_string(),
            "Major".to_string(),
            "Unknown".to_string()
        ]
    );
}
