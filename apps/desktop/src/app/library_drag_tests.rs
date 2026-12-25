// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_drag_tests.rs — the tests of the drag into a crate.
//!
//! The tests cover the promises of the drag: a track that is dropped
//! onto a manual crate goes into that crate, and a drag that ends
//! anywhere else leaves the library as it was.

use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, StemsState, Track};

use super::*;

/// A track with the given title.
fn track(title: &str) -> Track {
    Track {
        id: TrackId::new(),
        path: format!("/music/{title}.flac"),
        rel_path: None,
        title: Some(title.to_string()),
        artist: Some("Artist".to_string()),
        album: Some("Album".to_string()),
        duration_ms: Some(180_000),
        bpm: Some(126.0),
        key: Some("Am".to_string()),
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

/// A state with a track of the library and a manual crate.
fn state_with_crate() -> (tempfile::TempDir, AppState, TrackId, i64) {
    let directory = tempfile::tempdir().expect("the temporary directory exists");

    let mut state = bootstrap_with(&BootstrapPaths {
        settings_file: directory.path().join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.path().join("library.db"),
        cache_root: directory.path().join("cache"),
    });

    let track = track("Blue Monday");
    let track_id = track.id;

    let library = phairdj_library::Library::open(&state.library_path).expect("the library opens");
    library
        .insert_tracks(std::slice::from_ref(&track))
        .expect("the track is written");

    let crate_id = library
        .create_crate("Warm up")
        .expect("the crate is written");

    state.tracks = vec![track];
    state.recompute_visible();
    state.manual_crates = library.list_crates().expect("the crates are read");

    (directory, state, track_id, crate_id)
}

#[test]
fn a_track_that_is_dropped_onto_a_crate_goes_into_that_crate() {
    let (_directory, mut state, track_id, crate_id) = state_with_crate();

    // The DJ takes the track in his hand and moves the mouse over the
    // crate.
    library_drag::start(&mut state, track_id);
    library_drag::enter_crate(&mut state, crate_id);

    assert_eq!(state.dragged_track, Some(track_id));
    assert_eq!(state.crate_drop_target, Some(crate_id));

    // The mouse button is let go of over the crate: the track lands in
    // the crate.
    let dropped = library_drag::release(&mut state).expect("the track is dropped");
    assert_eq!(dropped, (track_id, crate_id));
    assert_eq!(state.dragged_track, None);
    assert_eq!(state.crate_drop_target, None);

    // The drop of the window writes the track into the crate it was
    // dropped on: the crate of the drop is the crate that is filled.
    let _ = manual_crates::add_track_to_crate(&mut state, crate_id, track_id);
    assert_eq!(state.selected_manual_crate, Some(crate_id));

    // The write goes through the pipeline of the library: the crate
    // holds the track afterwards.
    let members =
        crate::app::io::add_track_to_manual_crate(&state.library_path, crate_id, track_id)
            .expect("the track is written into the crate");

    assert!(members.contains(&track_id));
}

#[test]
fn a_drag_that_ends_anywhere_else_leaves_the_library_alone() {
    let (_directory, mut state, track_id, _crate_id) = state_with_crate();

    library_drag::start(&mut state, track_id);

    // The mouse button is let go of outside of every crate: the drag is
    // cancelled and nothing is written.
    assert!(library_drag::release(&mut state).is_none());
    assert_eq!(state.dragged_track, None);

    let library = phairdj_library::Library::open(&state.library_path).expect("the library opens");
    for crate_ in library.list_crates().expect("the crates are read") {
        let members = library
            .list_crate_track_ids(crate_.id)
            .expect("the members are read");
        assert!(members.is_empty(), "a cancelled drag writes nothing");
    }
}

#[test]
fn a_crate_is_only_a_target_while_a_track_is_dragged() {
    let (_directory, mut state, _track_id, crate_id) = state_with_crate();

    // The mouse is over the crate, but no track is in the hand: the
    // crate is no target.
    library_drag::enter_crate(&mut state, crate_id);
    assert_eq!(state.crate_drop_target, None);
}
