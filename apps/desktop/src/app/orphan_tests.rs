// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! app/orphan_tests.rs — the tests of the cleanup of the orphan tracks.
//!
//! A folder that the DJ takes out of the library leaves its tracks
//! behind in the database: they are orphans.  The cleanup removes them —
//! but never a track that a deck plays, and never a track that another
//! folder of the library still covers.

use phairdj_core::TrackId;
use phairdj_library::{Library, RemovalReport, Track};

use super::library_selection_tests::state_with;
use super::tests::temp_paths;
use super::*;

/// The paths of a start-up in a temporary directory.
fn paths_of(directory: &std::path::Path) -> BootstrapPaths {
    temp_paths(directory)
}

/// A track with the given path.
fn track_with_path(path: &std::path::Path) -> Track {
    let mut track = Track::new_from_path(path.to_string_lossy().to_string());
    track.content_hash = Some(format!("hash-{}", path.display()));
    track
}

/// Put a track into the database of the library.
fn insert_track(library_path: &std::path::Path, track: &Track) -> TrackId {
    let library = Library::open(library_path).expect("the library opens");
    library.insert_track(track).expect("the track is imported");
    track.id
}

/// The number of the tracks in the database of the library.
fn track_count(library_path: &std::path::Path) -> i64 {
    Library::open(library_path)
        .expect("the library opens")
        .count()
        .expect("the number of the tracks")
}

#[test]
fn a_track_that_no_music_folder_covers_leaves_the_library() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let root = directory.path().join("music");
    let orphan = directory.path().join("gone");

    let kept = track_with_path(&root.join("kept.wav"));
    let stray = track_with_path(&orphan.join("stray.wav"));
    insert_track(&paths.library_db, &kept);
    insert_track(&paths.library_db, &stray);

    let report = crate::app::io::clean_orphan_tracks(&paths.library_db, &[root], &[])
        .expect("the cleanup runs");

    assert_eq!(report.removed_count(), 1, "the orphan leaves the library");
    assert_eq!(track_count(&paths.library_db), 1, "the other track stays");
}

#[test]
fn the_cleanup_keeps_the_track_that_a_deck_plays() {
    let tracks = vec![track_with_path(std::path::Path::new("/music/orphan.wav"))];
    let mut state = state_with(tracks.clone());
    insert_track(&state.library_path, &tracks[0]);

    // The DJ loads the track onto the deck that has the focus.
    let _ = crate::app::update::library::load_onto_the_focused_deck(&mut state, tracks[0].id);
    assert_eq!(
        state.dj.deck(0).track_id,
        Some(tracks[0].id),
        "the track lies on the deck"
    );

    let protected = crate::app::update::library::protected_tracks(&state);
    assert!(
        protected.contains(&tracks[0].id),
        "the track that a deck plays is protected: {protected:?}"
    );

    let report = crate::app::io::clean_orphan_tracks(
        &state.library_path,
        &[std::path::PathBuf::from("/music/kept")],
        &protected,
    )
    .expect("the cleanup runs");

    assert_eq!(report.removed_count(), 0, "the set of the DJ keeps playing");
    assert_eq!(report.kept_on_deck.len(), 1);
    assert_eq!(track_count(&state.library_path), 1);
}

#[test]
fn the_cleanup_compares_the_tracks_with_the_folders_of_the_library() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    let folder = directory.path().join("music");
    let _ = update(
        &mut state,
        Message::MusicFolderChosen(Ok(Some(folder.clone()))),
    );

    let roots = crate::app::update::library::cleanup_roots(&state);
    assert!(
        roots.contains(&folder),
        "the folder of the DJ is one of the roots: {roots:?}"
    );
    assert!(
        roots.iter().all(|root| root.is_absolute()),
        "the roots are resolved: {roots:?}"
    );
}

#[test]
fn a_library_without_a_music_folder_is_not_cleaned() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    // The DJ takes the only folder of the library out.
    let _ = update(
        &mut state,
        Message::RemoveMusicFolder(PathBuf::from("~/Music")),
    );
    assert!(
        crate::app::update::library::cleanup_roots(&state).is_empty(),
        "the library has no folder any more"
    );

    let _ = update(&mut state, Message::CleanOrphanTracks);
    assert_eq!(
        state.last_error.as_deref(),
        Some("The library has no music folder."),
        "the DJ is told that there is nothing to clean"
    );
    assert!(!state.busy, "the library is not busy any more");
}

#[test]
fn the_notice_of_the_cleanup_names_the_tracks_that_stayed() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    let report = RemovalReport {
        removed: vec![TrackId::new()],
        kept_on_deck: vec![TrackId::new()],
        kept_covered: Vec::new(),
    };

    let _ = crate::app::update::library::orphan_tracks_cleaned(&mut state, report);

    let notice = state
        .cleanup_notice
        .clone()
        .expect("the notice of the cleanup");
    assert!(notice.contains("1 orphan track(s) removed"), "{notice}");
    assert!(notice.contains("1 track(s) stayed"), "{notice}");
}
