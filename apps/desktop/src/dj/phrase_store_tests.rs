// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/phrase_store_tests.rs — the persistence of the phrases of a track
//! (BPM-004).
//!
//! Acceptance criterion BPM-004.2: every detected section is stored with a
//! start time, an end time, a kind and a confidence value in the database.
//!
//! The tests work on synthetic tracks: a waveform with a known energy
//! profile and a beatgrid with a known tempo.

use phairdj_core::TrackId;
use phairdj_library::{Library, SectionKind, StoredPhrase};

use super::phrases::refresh_phrases;
use super::test_support::{
    classic_profile, deck_with_profile, library_with_track, studio_with_library, CONTENT_HASH,
    TRACK_PATH,
};
use super::{DjState, LoadedTrack, LoudnessMeasurement, DECK_A};

// ---------------------------------------------------------------------------
// The helpers
// ---------------------------------------------------------------------------

/// The phrases of the track of the tests, as they are stored.
///
/// The list holds the classic form of a dance track: a quiet intro, a
/// loud drop, a quiet break, a second drop and a quiet outro.
fn stored_phrases(track_id: TrackId) -> Vec<StoredPhrase> {
    let kinds = [
        SectionKind::Intro,
        SectionKind::Drop,
        SectionKind::Break,
        SectionKind::Drop,
        SectionKind::Outro,
    ];
    let labels = ["Intro", "Drop 1", "Break", "Drop 2", "Outro"];

    kinds
        .iter()
        .zip(labels.iter())
        .enumerate()
        .map(|(index, (kind, label))| StoredPhrase {
            track_id,
            position_index: index as u32,
            kind: *kind,
            label: (*label).to_string(),
            start_seconds: index as f32 * 16.0,
            end_seconds: (index + 1) as f32 * 16.0,
            start_frame: index as u64 * 705_600,
            confidence: 0.6 + index as f32 * 0.05,
        })
        .collect()
}

/// The track of the tests, as it is loaded onto a deck.
fn loaded_track(track_id: TrackId) -> LoadedTrack {
    LoadedTrack {
        path: std::path::PathBuf::from(TRACK_PATH),
        title: "Blue Monday".to_string(),
        artist: "Artist".to_string(),
        bpm: None,
        key: None,
        track_id: Some(track_id),
        content_hash: Some(CONTENT_HASH.to_string()),
        loudness: LoudnessMeasurement::none(),
    }
}

/// Put the measured track of the tests onto a deck.
fn measure_on_deck(state: &mut DjState) {
    let deck = deck_with_profile(&classic_profile());

    let slot = state.deck_mut(DECK_A).expect("the deck exists");
    slot.bpm = deck.bpm;
    slot.first_beat_frame = deck.first_beat_frame;
    slot.sample_rate = deck.sample_rate;
    slot.total_frames = deck.total_frames;
    slot.peaks = deck.peaks.clone();
}

// ---------------------------------------------------------------------------
// Storing the phrases
// ---------------------------------------------------------------------------

#[test]
fn the_detected_phrases_are_stored_in_the_library() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    measure_on_deck(&mut state);
    refresh_phrases(&mut state, DECK_A);

    let library = Library::open(&library_path).expect("the library opens");
    let stored = library
        .phrases_for_track(track_id)
        .expect("the phrases are read");

    assert_eq!(stored.len(), 5);
    assert_eq!(stored[0].kind, SectionKind::Intro);
    assert_eq!(stored[1].kind, SectionKind::Drop);
    assert_eq!(stored[2].kind, SectionKind::Break);
    assert_eq!(stored[3].kind, SectionKind::Drop);
    assert_eq!(stored[4].kind, SectionKind::Outro);
}

#[test]
fn the_stored_phrases_keep_the_labels_and_the_positions_of_the_measurement() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    measure_on_deck(&mut state);
    refresh_phrases(&mut state, DECK_A);

    let measured = state.phrases(DECK_A).to_vec();

    let library = Library::open(&library_path).expect("the library opens");
    let stored = library
        .phrases_for_track(track_id)
        .expect("the phrases are read");

    assert_eq!(stored.len(), measured.len());
    for (stored, marker) in stored.iter().zip(measured.iter()) {
        assert_eq!(stored.label, marker.label);
        assert_eq!(stored.kind, marker.kind);
        assert_eq!(stored.start_seconds, marker.start_seconds);
        assert_eq!(stored.end_seconds, marker.end_seconds);
        assert_eq!(stored.start_frame, marker.start_frame);
        assert_eq!(stored.confidence, marker.confidence);
    }
}

#[test]
fn a_deck_without_a_waveform_does_not_store_anything() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());
    let mut state = studio_with_library(&library_path, track_id);

    // The grid of the track is known, its waveform is not: the sections
    // of the track are unknown, not empty.
    {
        let slot = state.deck_mut(DECK_A).expect("the deck exists");
        slot.bpm = 120.0;
        slot.first_beat_frame = Some(0);
        slot.sample_rate = 44_100;
        slot.total_frames = 441_000;
    }

    refresh_phrases(&mut state, DECK_A);

    let library = Library::open(&library_path).expect("the library opens");
    assert!(library
        .phrases_for_track(track_id)
        .expect("the phrases are read")
        .is_empty());
}

// ---------------------------------------------------------------------------
// Reading the phrases
// ---------------------------------------------------------------------------

#[test]
fn loading_a_track_again_shows_the_stored_phrases_at_once() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    // The phrases of an earlier session.
    {
        let library = Library::open(&library_path).expect("the library opens");
        library
            .set_phrases(track_id, &stored_phrases(track_id))
            .expect("the phrases are stored");
    }

    let mut state = studio_with_library(&library_path, track_id);
    let _ = state.load_track(DECK_A, loaded_track(track_id));

    // The pills of the phrase strip are there before the waveform of the
    // track arrives: the measurement of the user is reused, not repeated.
    let markers = state.phrases(DECK_A);
    assert_eq!(markers.len(), 5);
    assert_eq!(markers[0].label, "Intro");
    assert_eq!(markers[1].label, "Drop 1");
    assert_eq!(markers[3].label, "Drop 2");
    assert_eq!(markers[4].label, "Outro");
    assert_eq!(markers[1].kind, SectionKind::Drop);
    assert_eq!(markers[1].start_frame, 705_600);

    // The track was not measured again to fill the strip.
    assert!(
        state.deck(DECK_A).peaks.is_none(),
        "the track must not be measured again on the load"
    );
}

#[test]
fn loading_a_track_the_library_does_not_know_shows_no_phrase() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    let mut state = studio_with_library(&library_path, track_id);
    let _ = state.load_track(DECK_A, loaded_track(track_id));

    assert!(state.phrases(DECK_A).is_empty());
}

#[test]
fn the_phrases_of_the_loaded_track_are_replaced_by_the_fresh_measurement() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    {
        let library = Library::open(&library_path).expect("the library opens");
        library
            .set_phrases(track_id, &stored_phrases(track_id))
            .expect("the phrases are stored");
    }

    let mut state = studio_with_library(&library_path, track_id);
    let _ = state.load_track(DECK_A, loaded_track(track_id));
    assert_eq!(state.phrases(DECK_A).len(), 5);

    // The waveform of the track arrives: the track is measured again and
    // the measurement replaces the stored phrases.
    measure_on_deck(&mut state);
    refresh_phrases(&mut state, DECK_A);

    let measured = state.phrases(DECK_A);
    assert_eq!(measured.len(), 5);
    assert_eq!(measured[1].label, "Drop 1");

    let library = Library::open(&library_path).expect("the library opens");
    let stored = library
        .phrases_for_track(track_id)
        .expect("the phrases are read");
    assert_eq!(stored.len(), 5);
    assert_eq!(stored[1].label, "Drop 1");
}

#[test]
fn a_track_without_an_identifier_has_no_stored_phrases() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, _track_id) = library_with_track(dir.path());

    let mut state = studio_with_library(&library_path, TrackId::new());
    let mut track = loaded_track(TrackId::new());
    track.track_id = None;

    let _ = state.load_track(DECK_A, track);

    assert!(state.phrases(DECK_A).is_empty());
}
