// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/content_id_tests.rs — the tests of the identifier of a file that
//! has none of its own.
//!
//! The identifier is the key of the lyrics cache of a track that was
//! dropped onto a deck.  It must be the same for the same content, it
//! must be different for a different content, and it must not depend on
//! the place the file lies in: a file that was moved or renamed has to
//! find its lyrics again.

use std::path::PathBuf;

use tempfile::TempDir;

use super::content_id::content_track_id;

/// A directory with a file of the given content.
fn file_with_content(directory: &TempDir, name: &str, content: &[u8]) -> PathBuf {
    let path = directory.path().join(name);
    std::fs::write(&path, content).expect("write the file");
    path
}

#[test]
fn the_same_file_always_has_the_same_identifier() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = file_with_content(&directory, "song.mp3", b"the content of the song");

    let first = content_track_id(&path).expect("the file can be read");
    let second = content_track_id(&path).expect("the file can be read");

    assert_eq!(first, second, "the identifier must be stable");
}

#[test]
fn a_file_that_was_moved_or_renamed_keeps_its_identifier() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let content = b"the content of the song";

    let before = file_with_content(&directory, "song.mp3", content);
    let after = file_with_content(&directory, "renamed-song.mp3", content);

    assert_eq!(
        content_track_id(&before).expect("the file can be read"),
        content_track_id(&after).expect("the file can be read"),
        "the identifier must not depend on the name of the file"
    );
}

#[test]
fn a_file_with_another_content_has_another_identifier() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let first = file_with_content(&directory, "one.mp3", b"the first song");
    let second = file_with_content(&directory, "two.mp3", b"the second song");

    assert_ne!(
        content_track_id(&first).expect("the file can be read"),
        content_track_id(&second).expect("the file can be read"),
        "another content must not share the identifier"
    );
}

#[test]
fn a_file_that_cannot_be_read_has_no_identifier() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let missing = directory.path().join("missing.mp3");

    assert_eq!(content_track_id(&missing), None);
}

#[test]
fn the_identifier_has_the_shape_of_an_identifier() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = file_with_content(&directory, "song.mp3", b"the content of the song");

    let identifier = content_track_id(&path)
        .expect("the file can be read")
        .to_string();

    assert_eq!(identifier.len(), 36, "the identifier must be complete");
    for part in identifier.split('-') {
        assert!(
            part.chars().all(|character| character.is_ascii_hexdigit()),
            "the identifier must hold hexadecimal digits only: {identifier}"
        );
    }
}

#[test]
fn a_big_file_is_hashed_as_a_whole() {
    // The hash reads the whole file: two files that share their first
    // kilobyte but not their end have different identifiers.
    let directory = tempfile::tempdir().expect("a temporary directory");

    let first = vec![b'a'; 128 * 1024];
    let mut second = vec![b'a'; 128 * 1024];
    second.push(b'b');

    let first_path = file_with_content(&directory, "first.mp3", &first);
    let second_path = file_with_content(&directory, "second.mp3", &second);

    assert_ne!(
        content_track_id(&first_path).expect("the file can be read"),
        content_track_id(&second_path).expect("the file can be read"),
    );
}
