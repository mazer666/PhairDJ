// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the filters of the track list.
//!
//! They cover the two promises the list makes: the harmonic filter only
//! shows the tracks that fit to the keys on the decks, and the clear
//! button empties the search field again.

use std::path::PathBuf;

use phairdj_core::TrackId;
use phairdj_library::{
    AnalysisState, ManualCrate, SmartCrate, SmartCrateFilter, StemsState, Track,
};

use super::*;
use crate::dj::{DjMessage, LoadedTrack, LoudnessMeasurement, DECK_A, DECK_B};

/// A track with the given title and key.
fn track(title: &str, key: Option<&str>) -> Track {
    Track {
        id: TrackId::new(),
        path: format!("/music/{title}.flac"),
        rel_path: None,
        title: Some(title.to_string()),
        artist: Some("Artist".to_string()),
        album: Some("Album".to_string()),
        duration_ms: Some(180_000),
        bpm: Some(128.0),
        key: key.map(str::to_string),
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

/// A state with the given tracks and without a key on the decks.
///
/// The state is built in a temporary directory, so no test ever
/// touches a real user path.
fn state_with(tracks: Vec<Track>) -> AppState {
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
    state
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

/// Load a track with the given key onto deck B.
fn load_onto_deck_b(state: &mut AppState, key: &str) {
    let _ = update(
        state,
        Message::Dj(DjMessage::LoadTrack {
            deck: DECK_B,
            track: LoadedTrack {
                path: PathBuf::from("/music/deck-b.flac"),
                title: "Deck B".to_string(),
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

/// The titles of the visible tracks.
fn visible_titles(state: &AppState) -> Vec<String> {
    state
        .visible_tracks
        .iter()
        .map(|track| track.title.clone().unwrap_or_default())
        .collect()
}

#[test]
fn the_harmonic_filter_keeps_the_tracks_that_fit_to_the_deck() {
    let mut state = state_with(vec![
        track("Fits", Some("Am")),
        track("Relative", Some("C")),
        track("Neighbour", Some("Em")),
    ]);
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::ToggleHarmonicFilter);

    assert!(state.harmonic_filter);
    let titles = visible_titles(&state);
    assert!(titles.contains(&"Fits".to_string()), "{titles:?}");
    assert!(titles.contains(&"Relative".to_string()), "{titles:?}");
    assert!(titles.contains(&"Neighbour".to_string()), "{titles:?}");
}

#[test]
fn the_harmonic_filter_drops_the_tracks_that_do_not_fit() {
    let mut state = state_with(vec![
        track("Fits", Some("Am")),
        track("DoesNotFit", Some("Db")),
        track("UnknownKey", None),
    ]);
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::ToggleHarmonicFilter);

    let titles = visible_titles(&state);
    assert_eq!(titles, vec!["Fits".to_string()]);
}

#[test]
fn the_harmonic_filter_is_off_by_default_and_shows_every_track() {
    let state = state_with(vec![track("Fits", Some("Am")), track("Other", Some("Db"))]);

    assert!(!state.harmonic_filter);
    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn the_harmonic_filter_can_be_switched_off_again() {
    let mut state = state_with(vec![track("Fits", Some("Am")), track("Other", Some("Db"))]);
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::ToggleHarmonicFilter);
    assert_eq!(visible_titles(&state).len(), 1);

    let _ = update(&mut state, Message::ToggleHarmonicFilter);
    assert!(!state.harmonic_filter);
    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn the_harmonic_filter_and_the_search_text_work_together() {
    let mut state = state_with(vec![
        track("Alpha", Some("Am")),
        track("Beta", Some("Am")),
        track("Gamma", Some("Db")),
    ]);
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::ToggleHarmonicFilter);
    let _ = update(&mut state, Message::FilterChanged("Alp".to_string()));

    assert_eq!(visible_titles(&state), vec!["Alpha".to_string()]);
}

#[test]
fn the_clear_button_empties_the_search_field() {
    let mut state = state_with(vec![track("Alpha", None), track("Beta", None)]);

    let _ = update(&mut state, Message::FilterChanged("alph".to_string()));
    assert_eq!(visible_titles(&state), vec!["Alpha".to_string()]);

    let _ = update(&mut state, Message::ClearSearch);

    assert!(state.filter_text.is_empty());
    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn the_clear_button_keeps_the_harmonic_filter() {
    let mut state = state_with(vec![track("Alpha", Some("Am")), track("Beta", Some("Db"))]);
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::ToggleHarmonicFilter);
    let _ = update(&mut state, Message::FilterChanged("a".to_string()));
    let _ = update(&mut state, Message::ClearSearch);

    assert!(state.harmonic_filter);
    assert_eq!(visible_titles(&state), vec!["Alpha".to_string()]);
}

// ---------------------------------------------------------------------------
// The crates of the quick library
// ---------------------------------------------------------------------------

#[test]
fn the_entry_all_tracks_takes_the_manual_crate_away() {
    let mut state = state_with(vec![track("Alpha", None), track("Beta", None)]);

    let alpha = state.tracks[0].id;
    state.manual_crates = vec![ManualCrate {
        id: 7,
        name: "Favourites".to_string(),
        created_at: 0,
    }];
    state
        .manual_crate_members
        .insert(7, [alpha].into_iter().collect());

    let _ = update(&mut state, Message::SelectManualCrate(Some(7)));
    assert_eq!(visible_titles(&state), vec!["Alpha".to_string()]);

    // The entry **All Tracks** takes the manual crate away as well: the
    // table shows every track of the library again.
    let _ = update(&mut state, Message::SelectAllTracks);

    assert!(state.selected_manual_crate.is_none());
    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn the_entry_all_tracks_takes_the_smart_crate_away() {
    let mut state = state_with(vec![track("Alpha", None), track("Beta", None)]);

    state.smart_crates = vec![SmartCrate {
        id: 3,
        name: "Everything".to_string(),
        filter: SmartCrateFilter::bpm_range(0.0, 1000.0),
        is_default: false,
        created_at: 0,
    }];

    let _ = update(&mut state, Message::SelectSmartCrate(Some(3)));
    assert_eq!(visible_titles(&state).len(), 2);

    let _ = update(&mut state, Message::SelectAllTracks);

    assert!(state.selected_smart_crate.is_none());
    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn the_entry_all_tracks_leaves_the_search_text_where_it_is() {
    let mut state = state_with(vec![track("Alpha", None), track("Beta", None)]);

    let _ = update(&mut state, Message::FilterChanged("Alp".to_string()));
    let _ = update(&mut state, Message::SelectAllTracks);

    // The search field is a filter of its own: the entry **All Tracks**
    // takes the crates away, not the text the DJ typed.
    assert_eq!(state.filter_text, "Alp".to_string());
    assert_eq!(visible_titles(&state), vec!["Alpha".to_string()]);
}

// ---------------------------------------------------------------------------
// The match of the studio
// ---------------------------------------------------------------------------

/// The titles of the tracks the quick library of the studio shows.
///
/// The quick library shows the same list as the library panel, so the
/// filter of the studio narrows it down as well.
fn quick_library_titles(state: &AppState) -> Vec<String> {
    crate::panels::studio::quick_library::table::shown_tracks(state)
        .iter()
        .map(|track| track.title.clone().unwrap_or_default())
        .collect()
}

#[test]
fn the_match_button_filters_the_library_by_the_key_of_the_focused_deck() {
    let mut state = state_with(vec![
        track("Fits", Some("Am")),
        track("DoesNotFit", Some("Db")),
        track("UnknownKey", None),
    ]);
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::ToggleFocusedKeyFilter);

    assert!(state.focused_key_filter);
    assert_eq!(visible_titles(&state), vec!["Fits".to_string()]);
}

#[test]
fn the_match_button_narrows_the_quick_library_of_the_studio() {
    let mut state = state_with(vec![
        track("Fits", Some("Am")),
        track("DoesNotFit", Some("Db")),
    ]);
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::ToggleFocusedKeyFilter);

    assert_eq!(quick_library_titles(&state), vec!["Fits".to_string()]);
}

#[test]
fn the_match_button_can_be_switched_off_again() {
    let mut state = state_with(vec![
        track("Fits", Some("Am")),
        track("DoesNotFit", Some("Db")),
    ]);
    load_onto_deck_a(&mut state, "Am");

    let _ = update(&mut state, Message::ToggleFocusedKeyFilter);
    assert_eq!(visible_titles(&state).len(), 1);

    let _ = update(&mut state, Message::ToggleFocusedKeyFilter);
    assert!(!state.focused_key_filter);
    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn the_match_button_follows_the_focused_deck() {
    let mut state = state_with(vec![
        track("FitsA", Some("Am")),
        track("FitsB", Some("Db")),
        track("FitsNeither", Some("E")),
    ]);
    load_onto_deck_a(&mut state, "Am");
    load_onto_deck_b(&mut state, "Db");

    // The focus starts on deck A, so the match follows its key.
    let _ = update(&mut state, Message::ToggleFocusedKeyFilter);
    assert_eq!(visible_titles(&state), vec!["FitsA".to_string()]);

    // The focus moves to deck B: the match follows the new key.
    let _ = update(&mut state, Message::Dj(DjMessage::ToggleFocusedDeck));
    assert_eq!(visible_titles(&state), vec!["FitsB".to_string()]);
}
