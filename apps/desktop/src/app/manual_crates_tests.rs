// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the manual crates of the window.
//!
//! They cover the promises of the panel: a crate is written with the
//! name the user typed, a crate is chosen and deleted, a track is added
//! to a crate and taken out of it again, and the list of the library
//! only shows the tracks of the chosen crate.

use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, ManualCrate, StemsState, Track};

use super::*;
use crate::app::io::{
    add_track_to_manual_crate, create_manual_crate, delete_manual_crate, load_manual_crate_members,
    remove_track_from_manual_crate,
};
use crate::model::SortKey;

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

    // The tracks are written into the library of the user: a crate can
    // only hold a track that the database knows.
    let library = phairdj_library::Library::open(&state.library_path).expect("the library opens");
    library
        .insert_tracks(&tracks)
        .expect("the tracks are written");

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

/// A crate of the user.
fn manual_crate(id: i64, name: &str) -> ManualCrate {
    ManualCrate {
        id,
        name: name.to_string(),
        created_at: 0,
    }
}

#[test]
fn the_name_of_the_field_is_taken_over() {
    let (_directory, mut state) = state_with(vec![track("Only")]);

    let _ = update(
        &mut state,
        Message::ManualCrateNameChanged("Bass Room".to_string()),
    );

    assert_eq!(state.manual_crate_name_input, "Bass Room");
}

#[test]
fn a_crate_without_a_name_is_refused_with_an_answer() {
    let (_directory, mut state) = state_with(vec![track("Only")]);

    let _ = update(&mut state, Message::CreateManualCrate);

    assert!(
        state.last_error.is_some(),
        "the window must say that the crate has no name"
    );
}

#[test]
fn a_crate_is_written_with_the_name_of_the_field() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    let _ = update(
        &mut state,
        Message::ManualCrateNameChanged("Bass Room".to_string()),
    );

    // The write goes through the library of the user; the crates are
    // read again afterwards, exactly as the window does it.
    let crates =
        create_manual_crate(&state.library_path, "Bass Room").expect("the crate is written");
    let _ = update(&mut state, Message::ManualCrateCreated(Ok(crates)));

    let saved = state
        .manual_crates
        .iter()
        .find(|value| value.name == "Bass Room")
        .expect("the crate is in the list");
    assert!(saved.id > 0);
    assert_eq!(state.manual_crate_name_input, "");
}

#[test]
fn a_deleted_crate_is_gone_after_it_was_read_again() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    let crates =
        create_manual_crate(&state.library_path, "Bass Room").expect("the crate is written");
    let _ = update(&mut state, Message::ManualCratesLoaded(Ok(crates)));

    let id = state
        .manual_crates
        .iter()
        .find(|value| value.name == "Bass Room")
        .expect("the crate is there")
        .id;

    let crates = delete_manual_crate(&state.library_path, id).expect("the crate is deleted");
    let _ = update(&mut state, Message::ManualCratesLoaded(Ok(crates)));

    assert!(!state
        .manual_crates
        .iter()
        .any(|value| value.name == "Bass Room"));
}

#[test]
fn a_crate_that_was_deleted_is_not_selected_anymore() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    state.manual_crates = vec![manual_crate(1, "Bass Room")];
    let _ = update(&mut state, Message::SelectManualCrate(Some(1)));
    assert_eq!(state.selected_manual_crate, Some(1));

    let _ = update(&mut state, Message::ManualCratesLoaded(Ok(Vec::new())));

    assert_eq!(state.selected_manual_crate, None);
}

#[test]
fn choosing_a_crate_filters_the_visible_tracks() {
    let (_directory, mut state) = state_with(vec![track("Slow"), track("Middle"), track("Fast")]);
    state.manual_crates = vec![manual_crate(1, "Bass Room")];
    let middle = state
        .tracks
        .iter()
        .find(|value| value.title.as_deref() == Some("Middle"))
        .expect("the track is there")
        .id;

    let _ = update(&mut state, Message::SelectManualCrate(Some(1)));
    let _ = update(
        &mut state,
        Message::ManualCrateMembersLoaded(Ok((1, vec![middle]))),
    );

    assert_eq!(visible_titles(&state), vec!["Middle".to_string()]);
}

#[test]
fn choosing_all_tracks_shows_every_track_again() {
    let (_directory, mut state) = state_with(vec![track("Slow"), track("Middle")]);
    state.manual_crates = vec![manual_crate(1, "Bass Room")];
    let middle = state
        .tracks
        .iter()
        .find(|value| value.title.as_deref() == Some("Middle"))
        .expect("the track is there")
        .id;

    let _ = update(&mut state, Message::SelectManualCrate(Some(1)));
    let _ = update(
        &mut state,
        Message::ManualCrateMembersLoaded(Ok((1, vec![middle]))),
    );
    assert_eq!(visible_titles(&state).len(), 1);

    let _ = update(&mut state, Message::SelectManualCrate(None));

    assert_eq!(visible_titles(&state).len(), 2);
}

#[test]
fn a_track_is_added_to_a_crate_and_read_back() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    let track_id = state.tracks[0].id;
    let crates =
        create_manual_crate(&state.library_path, "Bass Room").expect("the crate is written");
    let _ = update(&mut state, Message::ManualCratesLoaded(Ok(crates)));
    let crate_id = state.manual_crates[0].id;

    // The write goes through the library of the user; the members of the
    // crate are read again afterwards.
    let members = add_track_to_manual_crate(&state.library_path, crate_id, track_id)
        .expect("the track is added");
    let _ = update(
        &mut state,
        Message::ManualCrateMembersLoaded(Ok((crate_id, members))),
    );

    assert_eq!(
        state
            .manual_crate_members
            .get(&crate_id)
            .expect("the crate")
            .len(),
        1
    );
    assert_eq!(visible_titles(&state), vec!["Only".to_string()]);
}

#[test]
fn a_track_is_removed_from_a_crate() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    let track_id = state.tracks[0].id;
    let crates =
        create_manual_crate(&state.library_path, "Bass Room").expect("the crate is written");
    let _ = update(&mut state, Message::ManualCratesLoaded(Ok(crates)));
    let crate_id = state.manual_crates[0].id;

    let members = add_track_to_manual_crate(&state.library_path, crate_id, track_id)
        .expect("the track is added");
    let _ = update(
        &mut state,
        Message::ManualCrateMembersLoaded(Ok((crate_id, members))),
    );
    let _ = update(&mut state, Message::SelectManualCrate(Some(crate_id)));

    let members = remove_track_from_manual_crate(&state.library_path, crate_id, track_id)
        .expect("the track is removed");
    let _ = update(
        &mut state,
        Message::ManualCrateMembersLoaded(Ok((crate_id, members))),
    );

    assert!(state
        .manual_crate_members
        .get(&crate_id)
        .expect("the crate")
        .is_empty());
    assert!(visible_titles(&state).is_empty());
}

#[test]
fn the_membership_of_a_crate_is_read_from_the_library() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    let track_id = state.tracks[0].id;
    let crates =
        create_manual_crate(&state.library_path, "Bass Room").expect("the crate is written");
    let _ = update(&mut state, Message::ManualCratesLoaded(Ok(crates)));
    let crate_id = state.manual_crates[0].id;
    add_track_to_manual_crate(&state.library_path, crate_id, track_id).expect("the track is added");

    let members =
        load_manual_crate_members(&state.library_path, crate_id).expect("the members are read");

    assert_eq!(members, vec![track_id]);
}

#[test]
fn adding_a_track_without_a_crate_is_refused_with_an_answer() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    let track_id = state.tracks[0].id;

    let _ = update(&mut state, Message::AddTrackToManualCrate(track_id));

    assert!(
        state.last_error.is_some(),
        "the window must say that there is no crate yet"
    );
}

#[test]
fn a_crate_with_one_track_is_the_target_of_the_add_button() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    let track_id = state.tracks[0].id;
    let crates =
        create_manual_crate(&state.library_path, "Bass Room").expect("the crate is written");
    let _ = update(&mut state, Message::ManualCratesLoaded(Ok(crates)));

    let _ = update(&mut state, Message::AddTrackToManualCrate(track_id));

    // The only crate of the library is the target, and it is chosen, so
    // that the user sees where the track went.
    assert_eq!(state.selected_manual_crate, Some(state.manual_crates[0].id));
}

#[test]
fn removing_a_track_without_a_crate_is_refused_with_an_answer() {
    let (_directory, mut state) = state_with(vec![track("Only")]);
    let track_id = state.tracks[0].id;

    let _ = update(&mut state, Message::RemoveTrackFromManualCrate(track_id));

    assert!(
        state.last_error.is_some(),
        "the window must say that there is no crate to remove the track from"
    );
}

#[test]
fn the_list_is_sorted_by_the_title_inside_a_crate() {
    let (_directory, mut state) = state_with(vec![track("Gamma"), track("Alpha"), track("Beta")]);
    state.manual_crates = vec![manual_crate(1, "Bass Room")];
    let members: Vec<TrackId> = state.tracks.iter().map(|track| track.id).collect();

    let _ = update(&mut state, Message::SelectManualCrate(Some(1)));
    let _ = update(
        &mut state,
        Message::ManualCrateMembersLoaded(Ok((1, members))),
    );
    let _ = update(&mut state, Message::SortBy(SortKey::Title));

    assert_eq!(
        visible_titles(&state),
        vec!["Alpha".to_string(), "Beta".to_string(), "Gamma".to_string()]
    );
}
