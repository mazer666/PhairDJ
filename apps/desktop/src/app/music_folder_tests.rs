// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the music folders of the library.
//!
//! The DJ picks his music folders with the native dialog of the system
//! (Wave 51).  The tests cover the answer of the dialog: a folder that
//! was chosen joins the library and is written into the file of the
//! user, a folder that is already part of the library is not added a
//! second time, and a closed dialog is not a failure.

use std::path::PathBuf;

use super::tests::temp_paths;
use super::*;

/// The paths of a start-up in a temporary directory.
fn paths_of(directory: &std::path::Path) -> BootstrapPaths {
    temp_paths(directory)
}

#[test]
fn a_picked_folder_joins_the_library_and_the_file_of_the_user() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    let folder = directory.path().join("music");
    let _ = update(
        &mut state,
        Message::MusicFolderChosen(Ok(Some(folder.clone()))),
    );

    assert!(
        state.music_folders().contains(&folder),
        "the folder is part of the library: {:?}",
        state.music_folders()
    );

    // The file of the user keeps the folder: the library is the same
    // after the next start.
    settings_writer::flush(&state).expect("the settings are written");
    let text = std::fs::read_to_string(&paths.settings_file).unwrap();
    assert!(text.contains("music"), "{text}");
}

#[test]
fn a_folder_that_is_already_in_the_library_is_not_added_twice() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    let folder = directory.path().join("music");
    let _ = update(
        &mut state,
        Message::MusicFolderChosen(Ok(Some(folder.clone()))),
    );
    let _ = update(
        &mut state,
        Message::MusicFolderChosen(Ok(Some(folder.clone()))),
    );

    let folders = state.music_folders();
    assert_eq!(
        folders.iter().filter(|known| *known == &folder).count(),
        1,
        "the folder stands once in the list: {folders:?}"
    );
    assert!(
        state
            .last_error
            .as_ref()
            .is_some_and(|error| error.contains("already")),
        "the DJ is told that the folder is already there: {:?}",
        state.last_error
    );
}

#[test]
fn a_folder_is_taken_out_of_the_library() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    let folder = directory.path().join("music");
    let _ = update(
        &mut state,
        Message::MusicFolderChosen(Ok(Some(folder.clone()))),
    );
    let _ = update(&mut state, Message::RemoveMusicFolder(folder.clone()));

    assert!(
        !state.music_folders().contains(&folder),
        "the folder is not part of the library any more: {:?}",
        state.music_folders()
    );

    settings_writer::flush(&state).expect("the settings are written");
    let text = std::fs::read_to_string(&paths.settings_file).unwrap();
    assert!(
        !text.contains("music_roots = [\""),
        "the file of the user does not name the folder any more: {text}"
    );
}

#[test]
fn a_closed_dialog_is_not_a_failure() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    let _ = update(&mut state, Message::MusicFolderChosen(Ok(None)));

    assert!(
        state.last_error.is_none(),
        "the DJ closed the dialog: {:?}",
        state.last_error
    );
}

#[test]
fn a_failed_dialog_is_reported() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    let _ = update(
        &mut state,
        Message::MusicFolderChosen(Err("the dialog failed".to_string())),
    );

    assert_eq!(state.last_error.as_deref(), Some("the dialog failed"));
}

#[test]
fn the_folders_of_the_library_are_the_root_and_the_others() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths_of(directory.path());
    let mut state = bootstrap_with(&paths);

    assert_eq!(
        state.music_folders(),
        vec![PathBuf::from("~/Music")],
        "the library has the root of the settings"
    );

    let folder = directory.path().join("music");
    let _ = update(
        &mut state,
        Message::MusicFolderChosen(Ok(Some(folder.clone()))),
    );

    assert_eq!(
        state.music_folders(),
        vec![PathBuf::from("~/Music"), folder],
        "the folder joins the list of the library"
    );
}
