// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the key of a deck.
//!
//! The key of the track comes from the library; the deck keeps it, so
//! that the studio can show the badge of the Camelot wheel and the
//! library can mark the tracks that fit harmonically to it.

use super::*;

/// A track with a key for the tests.
fn track_with_key(title: &str, key: &str) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from(format!("/music/{title}.flac")),
        title: title.to_string(),
        artist: "Artist".to_string(),
        bpm: Some(124.0),
        key: Some(key.to_string()),
        track_id: None,
        content_hash: None,
        loudness: LoudnessMeasurement::none(),
    }
}

#[test]
fn an_empty_deck_has_no_key() {
    let state = DjState::without_engine();

    assert!(state.deck(DECK_A).key.is_none());
    assert!(state.deck(DECK_B).key.is_none());
}

#[test]
fn the_key_of_the_track_is_kept_by_the_deck() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track_with_key("Blue Monday", "Am"),
        },
    );

    assert_eq!(state.deck(DECK_A).key.as_deref(), Some("Am"));
}

#[test]
fn a_track_without_a_key_leaves_the_deck_without_one() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track_with_key("Blue Monday", "Am"),
        },
    );
    assert!(state.deck(DECK_A).key.is_some());

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: PathBuf::from("/music/Purple Rain.flac"),
                title: "Purple Rain".to_string(),
                artist: "Artist".to_string(),
                bpm: None,
                key: None,
                track_id: None,
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        },
    );

    assert!(state.deck(DECK_A).key.is_none());
}

#[test]
fn the_key_of_a_code_of_the_wheel_is_kept_as_it_is() {
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_B,
            track: track_with_key("Blue Monday", "8A"),
        },
    );

    assert_eq!(state.deck(DECK_B).key.as_deref(), Some("8A"));
}
