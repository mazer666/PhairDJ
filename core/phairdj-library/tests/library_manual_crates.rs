// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests of the manual crates (LIB-006 AC1 and AC4).
//!
//! The tests cover the promises of a manual crate: a track can be added
//! to it and removed from it, the membership survives a restart, adding a
//! track twice changes nothing, and a track that leaves the library
//! leaves every crate it was in.

use phairdj_library::{Library, Track};

/// A library in a temporary directory with one track in it.
fn library_with_track() -> (tempfile::TempDir, Library, Track) {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let library = Library::open(directory.path().join("library.db")).expect("the library opens");
    let mut track = Track::new_from_path("/music/song.flac");
    track.title = Some("Song".to_string());
    track.artist = Some("Artist".to_string());
    library.insert_track(&track).expect("the track is written");
    (directory, library, track)
}

#[test]
fn a_crate_is_created_and_listed() {
    let (_directory, library, _track) = library_with_track();

    let id = library
        .create_crate("Bass Room")
        .expect("the crate is created");

    let crates = library.list_crates().expect("the crates are listed");
    assert_eq!(crates.len(), 1);
    assert_eq!(crates[0].id, id);
    assert_eq!(crates[0].label(), "Bass Room");
}

#[test]
fn a_crate_without_a_name_is_refused() {
    let (_directory, library, _track) = library_with_track();

    let error = library
        .create_crate("   ")
        .expect_err("the crate must be refused");

    assert!(
        error.to_string().contains("must not be empty"),
        "unexpected error: {error}"
    );
    assert!(library.list_crates().expect("listed").is_empty());
}

#[test]
fn a_crate_is_renamed() {
    let (_directory, library, _track) = library_with_track();
    let id = library
        .create_crate("Old Name")
        .expect("the crate is created");

    let changed = library
        .rename_crate(id, "New Name")
        .expect("the crate is renamed");

    assert!(changed);
    assert_eq!(
        library.get_crate(id).expect("the crate is there").name,
        "New Name"
    );
}

#[test]
fn renaming_a_crate_that_does_not_exist_is_not_an_error() {
    let (_directory, library, _track) = library_with_track();

    let changed = library
        .rename_crate(4711, "Nothing")
        .expect("the rename answers");

    assert!(!changed);
}

#[test]
fn a_crate_is_deleted() {
    let (_directory, library, _track) = library_with_track();
    let id = library
        .create_crate("Temporary")
        .expect("the crate is created");

    let deleted = library.delete_crate(id).expect("the crate is deleted");

    assert!(deleted);
    assert!(library.list_crates().expect("listed").is_empty());
}

#[test]
fn a_track_is_added_to_a_crate_and_read_back() {
    let (_directory, library, track) = library_with_track();
    let id = library
        .create_crate("Warm-Up")
        .expect("the crate is created");

    library
        .add_track_to_crate(id, track.id)
        .expect("the track is added");

    let tracks = library
        .list_crate_tracks(id)
        .expect("the tracks are listed");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].id, track.id);
    assert_eq!(tracks[0].title.as_deref(), Some("Song"));
}

#[test]
fn adding_a_track_twice_changes_nothing() {
    let (_directory, library, track) = library_with_track();
    let id = library
        .create_crate("Warm-Up")
        .expect("the crate is created");

    let first = library
        .add_track_to_crate(id, track.id)
        .expect("the track is added");
    let second = library
        .add_track_to_crate(id, track.id)
        .expect("the track is added again");

    assert!(first);
    assert!(!second, "the second add must not change the crate");
    assert_eq!(
        library.list_crate_tracks(id).expect("listed").len(),
        1,
        "the crate must not hold the track twice"
    );
}

#[test]
fn a_track_is_removed_from_a_crate() {
    let (_directory, library, track) = library_with_track();
    let id = library
        .create_crate("Warm-Up")
        .expect("the crate is created");
    library
        .add_track_to_crate(id, track.id)
        .expect("the track is added");

    let removed = library
        .remove_track_from_crate(id, track.id)
        .expect("the track is removed");

    assert!(removed);
    assert!(library.list_crate_tracks(id).expect("listed").is_empty());
}

#[test]
fn removing_a_track_that_is_not_in_the_crate_is_not_an_error() {
    let (_directory, library, track) = library_with_track();
    let id = library
        .create_crate("Warm-Up")
        .expect("the crate is created");

    let removed = library
        .remove_track_from_crate(id, track.id)
        .expect("the removal answers");

    assert!(!removed);
}

#[test]
fn the_membership_keeps_the_order_the_user_gave_it() {
    let (_directory, library, _) = library_with_track();
    let mut first = Track::new_from_path("/music/first.flac");
    first.title = Some("First".to_string());
    let mut second = Track::new_from_path("/music/second.flac");
    second.title = Some("Second".to_string());
    let mut third = Track::new_from_path("/music/third.flac");
    third.title = Some("Third".to_string());
    library.insert_track(&first).expect("first");
    library.insert_track(&second).expect("second");
    library.insert_track(&third).expect("third");

    let id = library.create_crate("Set").expect("the crate is created");
    library.add_track_to_crate(id, third.id).expect("third");
    library.add_track_to_crate(id, first.id).expect("first");
    library.add_track_to_crate(id, second.id).expect("second");

    let titles: Vec<String> = library
        .list_crate_tracks(id)
        .expect("listed")
        .into_iter()
        .map(|track| track.title.unwrap_or_default())
        .collect();
    assert_eq!(titles, vec!["Third", "First", "Second"]);
}

#[test]
fn a_track_that_leaves_the_library_leaves_every_crate() {
    // LIB-006 AC4: no dangling reference is left behind.
    let (_directory, library, track) = library_with_track();
    let first = library.create_crate("One").expect("the crate is created");
    let second = library.create_crate("Two").expect("the crate is created");
    library.add_track_to_crate(first, track.id).expect("added");
    library.add_track_to_crate(second, track.id).expect("added");

    library.delete(track.id).expect("the track is deleted");

    assert!(library.list_crate_tracks(first).expect("listed").is_empty());
    assert!(library
        .list_crate_tracks(second)
        .expect("listed")
        .is_empty());

    // The rows of the membership are gone as well — the cascade of the
    // database did the work, not the application.
    let remaining = library.list_crate_track_ids(first).expect("ids");
    assert!(remaining.is_empty());
}

#[test]
fn a_crate_that_is_deleted_takes_its_membership_with_it() {
    let (_directory, library, track) = library_with_track();
    let id = library.create_crate("One").expect("the crate is created");
    library.add_track_to_crate(id, track.id).expect("added");

    library.delete_crate(id).expect("the crate is deleted");

    // The track itself is untouched — only the membership is gone.
    assert_eq!(library.count().expect("count"), 1);
    let crate_ = library.list_crates().expect("listed");
    assert!(crate_.is_empty());
}

#[test]
fn the_membership_survives_a_restart() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let path = directory.path().join("library.db");
    let track_id;
    let crate_id;
    {
        let library = Library::open(&path).expect("the library opens");
        let mut track = Track::new_from_path("/music/song.flac");
        track.title = Some("Song".to_string());
        library.insert_track(&track).expect("the track is written");
        crate_id = library
            .create_crate("Warm-Up")
            .expect("the crate is created");
        library
            .add_track_to_crate(crate_id, track.id)
            .expect("the track is added");
        track_id = track.id;
    }

    let library = Library::open(&path).expect("the library opens again");

    let tracks = library.list_crate_tracks(crate_id).expect("listed");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].id, track_id);
}

#[test]
fn a_track_that_does_not_exist_is_refused() {
    let (_directory, library, _) = library_with_track();
    let id = library
        .create_crate("Warm-Up")
        .expect("the crate is created");

    let error = library
        .add_track_to_crate(id, phairdj_core::TrackId::new())
        .expect_err("the track must be refused");

    assert!(
        error.to_string().contains("database error"),
        "unexpected error: {error}"
    );
}
