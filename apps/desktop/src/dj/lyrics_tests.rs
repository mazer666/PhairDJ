// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/lyrics_tests.rs — the tests of the live lyrics (LYR-001, LYR-002).
//!
//! The tests check the three cases of the resolution: the lyrics arrive
//! for the track that is on the deck, they arrive for a track that is not
//! on the deck any more, and there are no local lyrics at all.  The
//! fourth test checks the place of the playhead, the value the panel
//! marks the active line with.

use std::path::PathBuf;

use phairdj_core::TrackId;
use phairdj_lyrics::{LyricLine, Lyrics, LyricsSource};

use super::lyrics::{active_line_index, apply_lyrics, lyrics_position_ms, LyricsOutcome};
use super::{DjState, DECK_A, NO_LOCAL_LYRICS_NOTICE};

/// The sample rate of the tests: 44 100 Hz.
const SAMPLE_RATE: u32 = 44_100;

/// A lyric set with two lines.
fn lyrics(track_id: TrackId) -> Lyrics {
    Lyrics::new(
        track_id,
        LyricsSource::Sidecar,
        vec![
            LyricLine {
                start_ms: 0,
                end_ms: 1_000,
                text: "The first line".to_string(),
            },
            LyricLine {
                start_ms: 1_000,
                end_ms: 2_000,
                text: "The second line".to_string(),
            },
        ],
    )
}

/// A studio with a track on deck A.
fn studio_with_track(track_id: TrackId) -> DjState {
    let mut state = DjState::without_engine();

    if let Some(slot) = state.deck_mut(DECK_A) {
        slot.path = Some(PathBuf::from("/tmp/phairdj-test-track.mp3"));
        slot.track_id = Some(track_id);
        slot.title = "Test track".to_string();
    }

    state
}

#[test]
fn lyrics_ready_fills_the_deck_with_the_lyrics() {
    let track_id = TrackId::new();
    let mut state = studio_with_track(track_id);

    apply_lyrics(
        &mut state,
        DECK_A,
        track_id,
        LyricsOutcome::Found(lyrics(track_id)),
    );

    let deck = state.deck(DECK_A);
    let found = deck.lyrics().expect("the lyrics are on the deck");
    assert_eq!(found.lines.len(), 2);
    assert_eq!(found.source, LyricsSource::Sidecar);
    assert_eq!(deck.lyrics_notice(), None);
}

#[test]
fn lyrics_ready_ignores_a_track_that_is_not_on_the_deck() {
    let track_id = TrackId::new();
    let mut state = studio_with_track(track_id);

    // The resolution of another track finishes after a new track was
    // loaded: the deck keeps the track it holds.
    apply_lyrics(
        &mut state,
        DECK_A,
        TrackId::new(),
        LyricsOutcome::Found(lyrics(track_id)),
    );

    let deck = state.deck(DECK_A);
    assert!(deck.lyrics().is_none());
    assert_eq!(deck.lyrics_notice(), None);
}

#[test]
fn lyrics_ready_reports_that_no_local_lyrics_were_found() {
    let track_id = TrackId::new();
    let mut state = studio_with_track(track_id);

    apply_lyrics(&mut state, DECK_A, track_id, LyricsOutcome::NotFound);

    let deck = state.deck(DECK_A);
    assert!(deck.lyrics().is_none());
    assert_eq!(
        deck.lyrics_notice(),
        Some(NO_LOCAL_LYRICS_NOTICE),
        "the deck says that no local lyrics were found"
    );
}

#[test]
fn lyrics_ready_reports_a_failed_resolution() {
    let track_id = TrackId::new();
    let mut state = studio_with_track(track_id);

    apply_lyrics(
        &mut state,
        DECK_A,
        track_id,
        LyricsOutcome::Failed("the cache is not readable".to_string()),
    );

    let deck = state.deck(DECK_A);
    assert!(deck.lyrics().is_none());
    assert_eq!(deck.lyrics_notice(), Some("the cache is not readable"));
}

#[test]
fn the_position_of_the_playhead_follows_the_frames_of_the_engine() {
    // One second of the track at the sample rate of the engine.
    assert_eq!(lyrics_position_ms(44_100, SAMPLE_RATE, 1.0), 1_000);

    // The engine counts the frames of the track that left the deck, so
    // the tempo of the deck does not move the playhead in the track.
    assert_eq!(lyrics_position_ms(44_100, SAMPLE_RATE, 1.25), 1_000);

    // A deck without a usable speed plays at normal speed.
    assert_eq!(lyrics_position_ms(44_100, SAMPLE_RATE, 0.0), 1_000);

    // A deck without a sample rate has no place to show.
    assert_eq!(lyrics_position_ms(44_100, 0, 1.0), 0);
}

#[test]
fn the_active_line_is_the_line_that_contains_the_playhead() {
    let track_id = TrackId::new();
    let lyrics = lyrics(track_id);

    // The playhead is at 1 000 ms: the second line begins there and the
    // first line ended there.
    let position_frames = 44_100;
    assert_eq!(
        active_line_index(&lyrics, position_frames, SAMPLE_RATE, 1.0),
        Some(1)
    );

    // The playhead is at 500 ms: the first line is sung.
    assert_eq!(
        active_line_index(&lyrics, 22_050, SAMPLE_RATE, 1.0),
        Some(0)
    );

    // The first line begins with the track, so it is sung right away.
    assert_eq!(active_line_index(&lyrics, 0, SAMPLE_RATE, 1.0), Some(0));

    // After the last line there is nothing to sing.
    assert_eq!(active_line_index(&lyrics, 132_300, SAMPLE_RATE, 1.0), None);
}
