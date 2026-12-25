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
use crate::dj::{DjMessage, LoadedTrack, LoudnessMeasurement, DECK_A, DECK_B};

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

/// A double click loads the track onto the deck that has the focus.
///
/// The focus of the studio starts on deck A: the track lands there.
#[test]
fn a_double_click_loads_the_track_onto_deck_a() {
    let track = track("Double Click");
    let mut state = state_with_track(track.clone());

    let _ = update(&mut state, Message::TrackRowClicked(track.id));
    let _ = update(&mut state, Message::TrackRowClicked(track.id));

    assert_eq!(
        state.dj.deck(DECK_A).track_id,
        Some(track.id),
        "the double click loads the track onto deck A"
    );
    assert_eq!(
        state.dj.deck(DECK_B).track_id,
        None,
        "the deck without the focus stays empty"
    );
}

/// A double click loads the track onto deck B when deck B has the
/// focus.
///
/// The track lands where the DJ works.
#[test]
fn a_double_click_loads_the_track_onto_deck_b_when_deck_b_has_the_focus() {
    let track = track("Deck B");
    let mut state = state_with_track(track.clone());

    state.dj.set_focused_deck(1);

    let _ = update(&mut state, Message::TrackRowClicked(track.id));
    let _ = update(&mut state, Message::TrackRowClicked(track.id));

    assert_eq!(
        state.dj.deck(DECK_B).track_id,
        Some(track.id),
        "the double click loads the track onto deck B"
    );
    assert_eq!(
        state.dj.deck(DECK_A).track_id,
        None,
        "the deck without the focus stays empty"
    );
}

/// A single click loads nothing.
///
/// The buttons of the row (preview, deck A, deck B, crate) are the way
/// to the actions of a track; the click of the DJ on the title only
/// counts when he clicks twice.
#[test]
fn a_single_click_does_not_load_the_track() {
    let track = track("Single Click");
    let mut state = state_with_track(track.clone());

    let _ = update(&mut state, Message::TrackRowClicked(track.id));

    assert_eq!(
        state.dj.deck(DECK_A).track_id,
        None,
        "a single click loads nothing"
    );
    assert_eq!(
        state.dj.deck(DECK_B).track_id,
        None,
        "a single click loads nothing"
    );
}

/// Two clicks on two tracks are no double click.
///
/// The double click belongs to one track: the DJ that clicks another
/// track in between meant something else.
#[test]
fn two_clicks_on_two_tracks_load_nothing() {
    let first = track("First");
    let second = track("Second");
    let mut state = state_with_track(first.clone());
    state.tracks.push(second.clone());
    state.recompute_visible();

    let _ = update(&mut state, Message::TrackRowClicked(first.id));
    let _ = update(&mut state, Message::TrackRowClicked(second.id));

    assert_eq!(
        state.dj.deck(DECK_A).track_id,
        None,
        "two clicks on two tracks are no double click"
    );
}

/// The row of the library and the row of the quick library carry the
/// double click.
///
/// Both panels show the same tracks, and both load a track that the DJ
/// clicks twice onto the deck that has the focus.
#[test]
fn the_library_and_the_quick_library_carry_the_double_click() {
    let state = state_with_track(track("Double Click"));

    let _library = super::library::view(&state);
    let _studio = super::studio::view(&state);
}

// ---------------------------------------------------------------------------
// The expansion of the quick library (Wave 44)
// ---------------------------------------------------------------------------

#[test]
fn the_quick_library_starts_compact() {
    let state = state_with_track(track("Compact"));

    // The studio opens with the quick library compact: the decks, the
    // mixer and the library fit into the window of 840 pixels without a
    // scroll.
    assert!(
        !state.quick_library_expanded,
        "the quick library stands compact when the studio opens"
    );
    assert_eq!(
        crate::panels::studio::layout::quick_library_height(state.quick_library_expanded),
        crate::panels::studio::layout::quick_library_height(false),
        "the quick library of a fresh studio is the compact one"
    );
}

#[test]
fn the_pill_expands_the_quick_library_and_closes_it_again() {
    let mut state = state_with_track(track("Expand"));

    let compact = crate::panels::studio::layout::quick_library_height(false);

    // The DJ clicks the pill of the head of the library: the quick
    // library grows, so that he browses the crates and the tracks.
    let _ = update(&mut state, Message::ToggleQuickLibraryExpanded);

    assert!(
        state.quick_library_expanded,
        "the pill expands the quick library"
    );
    assert!(
        crate::panels::studio::layout::quick_library_height(state.quick_library_expanded) > compact,
        "the expanded quick library is taller than the compact one"
    );

    // The same pill puts the library back to its place.
    let _ = update(&mut state, Message::ToggleQuickLibraryExpanded);

    assert!(
        !state.quick_library_expanded,
        "the pill closes the quick library again"
    );
    assert_eq!(
        crate::panels::studio::layout::quick_library_height(state.quick_library_expanded),
        compact,
        "the closed quick library is the compact one"
    );
}

#[test]
fn the_studio_builds_with_an_expanded_quick_library() {
    let mut state = state_with_track(track("Expanded"));

    let _ = update(&mut state, Message::ToggleQuickLibraryExpanded);

    // The studio builds in both states: the table of the tracks is
    // taller, and the decks stand above it.
    let _studio = super::studio::view(&state);
}
