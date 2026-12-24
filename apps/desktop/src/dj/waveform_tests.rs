// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/waveform_tests.rs — the waveform that arrives in the background.
//!
//! The waveform of a track is measured in a worker thread, because the
//! measurement decodes the whole file.  The tests check what happens
//! when the result arrives: it fills the deck of the track it was
//! measured for, and it is dropped when the deck holds another track by
//! then.

use phairdj_audio::WaveformPeaks;

use super::test_support::loaded_track;
use super::*;

/// The peaks of a track that was measured.
fn measured_peaks() -> WaveformPeaks {
    WaveformPeaks {
        peaks_min: vec![-0.5, -0.2],
        peaks_max: vec![0.4, 0.9],
    }
}

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// Load a track onto a deck and answer with the request of its waveform.
fn load(state: &mut DjState, deck: u32, path: &str) -> WaveformRequest {
    let _ = update(
        state,
        DjMessage::LoadTrack {
            deck,
            track: loaded_track(path),
        },
    );

    state
        .waveform_request(deck)
        .expect("the deck waits for the waveform of its track")
}

#[test]
fn the_waveform_fills_the_deck_when_it_arrives() {
    let mut state = headless();
    let request = load(&mut state, DECK_A, "/music/first.flac");

    assert!(state.deck(DECK_A).peaks.is_none());

    let _ = update(
        &mut state,
        DjMessage::WaveformReady {
            request,
            peaks: Some(measured_peaks()),
        },
    );

    let stored = state
        .deck(DECK_A)
        .peaks
        .as_ref()
        .expect("the peaks are on the deck");
    assert_eq!(stored.peaks_min.len(), 2);
    assert_eq!(stored.peaks_max[1], 0.9);
}

#[test]
fn the_waveform_of_a_replaced_track_is_dropped() {
    let mut state = headless();

    // The first track is measured in the background.
    let first = load(&mut state, DECK_A, "/music/first.flac");

    // Before the measurement arrives, another track is loaded onto the
    // same deck.
    let second = load(&mut state, DECK_A, "/music/second.flac");

    // The measurement of the first track arrives late.
    let _ = update(
        &mut state,
        DjMessage::WaveformReady {
            request: first,
            peaks: Some(measured_peaks()),
        },
    );

    assert!(
        state.deck(DECK_A).peaks.is_none(),
        "the waveform of a replaced track must not reach the deck"
    );
    assert!(
        state.errors().is_empty(),
        "a waveform that was dropped is not an error"
    );

    // The measurement of the track that is on the deck is used.
    let _ = update(
        &mut state,
        DjMessage::WaveformReady {
            request: second,
            peaks: Some(measured_peaks()),
        },
    );

    assert!(state.deck(DECK_A).peaks.is_some());
}

#[test]
fn the_waveform_of_a_track_that_is_loaded_twice_is_dropped() {
    let mut state = headless();

    // The same file is loaded twice: the second load is a new track for
    // the deck, even though the file is the same one.
    let first = load(&mut state, DECK_A, "/music/first.flac");
    let second = load(&mut state, DECK_A, "/music/first.flac");

    let _ = update(
        &mut state,
        DjMessage::WaveformReady {
            request: first.clone(),
            peaks: Some(measured_peaks()),
        },
    );

    assert!(state.deck(DECK_A).peaks.is_none());
    assert_ne!(first.generation, second.generation);
}

#[test]
fn a_waveform_that_could_not_be_measured_is_reported() {
    let mut state = headless();
    let request = load(&mut state, DECK_A, "/music/first.flac");

    let _ = update(
        &mut state,
        DjMessage::WaveformReady {
            request,
            peaks: None,
        },
    );

    assert_eq!(state.errors().len(), 1);
    assert!(state.deck(DECK_A).peaks.is_none());
}

#[test]
fn the_waveform_of_a_deck_is_stored_in_the_library() {
    let directory = tempfile::tempdir().expect("the directory");
    let (library_path, track_id) = super::test_support::library_with_track(directory.path());

    let mut state = DjState::without_engine();
    state.set_library_path(library_path.clone());

    // The track of the library is loaded with its hash, so the studio
    // knows that the waveform belongs to this file.
    let mut track = loaded_track(super::test_support::TRACK_PATH);
    track.track_id = Some(track_id);
    track.content_hash = Some(super::test_support::CONTENT_HASH.to_string());

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track,
        },
    );

    let request = state
        .waveform_request(DECK_A)
        .expect("the deck waits for the waveform of its track");

    // The waveform the studio draws has the resolution of the studio.
    let bins = WAVEFORM_BINS as usize;
    let peaks = WaveformPeaks {
        peaks_min: vec![-0.5; bins],
        peaks_max: vec![0.5; bins],
    };

    let _ = update(
        &mut state,
        DjMessage::WaveformReady {
            request,
            peaks: Some(peaks),
        },
    );

    let library = phairdj_library::Library::open(&library_path).expect("the library opens");
    let stored = library
        .waveform_peaks_for_track(track_id, super::test_support::CONTENT_HASH)
        .expect("the waveform is read")
        .expect("the waveform is stored");

    assert_eq!(stored.0.len(), bins * 2);
    assert_eq!(stored.1, state.sample_rate());
}
