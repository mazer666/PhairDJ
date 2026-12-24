// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the files that are dropped onto the window.
//!
//! They cover the extension a file must carry and the deck that takes
//! a dropped file.

use std::path::Path;

use crate::dj::{DECK_A, DECK_B};
use crate::drop::{
    deck_for_drop, dropped_notice, is_audio_file, rejected_notice, title_of, AUDIO_EXTENSIONS,
};

/// The path of a file with the given name.
fn path(name: &str) -> &Path {
    Path::new(name)
}

#[test]
fn the_list_of_the_audio_extensions_is_the_one_of_the_studio() {
    assert_eq!(
        AUDIO_EXTENSIONS,
        ["wav", "flac", "mp3", "ogg", "aiff", "m4a"]
    );
}

#[test]
fn the_audio_extensions_are_accepted() {
    for name in [
        "track.wav",
        "track.flac",
        "track.mp3",
        "track.ogg",
        "track.aiff",
        "track.m4a",
    ] {
        assert!(is_audio_file(path(name)), "{name}");
    }
}

#[test]
fn the_extension_is_read_in_any_case() {
    assert!(is_audio_file(path("Track.WAV")));
    assert!(is_audio_file(path("Track.Flac")));
}

#[test]
fn a_file_without_an_audio_extension_is_refused() {
    for name in [
        "cover.jpg",
        "notes.txt",
        "playlist.m3u",
        "song.mp4",
        "archive.zip",
    ] {
        assert!(!is_audio_file(path(name)), "{name}");
    }
}

#[test]
fn a_file_without_an_extension_is_refused() {
    assert!(!is_audio_file(path("track")));
}

#[test]
fn deck_a_takes_the_file_while_it_is_idle() {
    assert_eq!(deck_for_drop(false, false), DECK_A);
    assert_eq!(deck_for_drop(false, true), DECK_A);
}

#[test]
fn deck_b_takes_the_file_when_deck_a_plays_and_deck_b_is_idle() {
    assert_eq!(deck_for_drop(true, false), DECK_B);
}

#[test]
fn deck_a_takes_the_file_when_both_decks_play() {
    assert_eq!(deck_for_drop(true, true), DECK_A);
}

#[test]
fn the_notice_names_the_file_and_the_deck() {
    let notice = dropped_notice(path("/music/Blue Monday.flac"), DECK_B);

    assert!(notice.contains("Blue Monday.flac"), "{notice}");
    assert!(notice.contains("deck B"), "{notice}");
}

#[test]
fn the_notice_of_a_refused_file_names_the_file() {
    let notice = rejected_notice(path("/music/cover.jpg"));

    assert!(notice.contains("cover.jpg"), "{notice}");
    assert!(notice.contains("not an audio file"), "{notice}");
}

#[test]
fn the_title_of_a_dropped_file_is_its_name() {
    assert_eq!(title_of(path("/music/Blue Monday.flac")), "Blue Monday");
    assert_eq!(title_of(path("/")), "Dropped track");
}
