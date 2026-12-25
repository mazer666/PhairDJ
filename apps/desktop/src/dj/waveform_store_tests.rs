// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/waveform_store_tests.rs — the tests of the cached waveform.
//!
//! The waveform of a track is the shape of its material.  Computing it
//! means decoding the whole file, so the studio keeps the result in the
//! library and reads it again the next time the track is loaded.
//!
//! The tests cover the three promises the cache makes:
//!
//!   * a track that is loaded again shows its waveform at once;
//!   * a waveform that was computed from another version of the file is
//!     not handed out;
//!   * a waveform is stored when the extraction of the track is done.

use super::background_messages::BackgroundMessage;
use super::test_support::{library_with_track, CONTENT_HASH};
use super::*;
use phairdj_core::TrackId;
use phairdj_library::Library;

/// The peaks of the tests: the lower and the upper bound of every bin
/// the studio draws.
fn peaks() -> Vec<f32> {
    let mut flat = Vec::with_capacity(WAVEFORM_BINS as usize * 2);

    for bin in 0..WAVEFORM_BINS as usize {
        let value = bin as f32 / 1_000.0;
        flat.push(-value);
        flat.push(value);
    }

    flat
}

/// The lower bounds of the peaks of the tests.
fn lower_bounds() -> Vec<f32> {
    peaks().iter().step_by(2).copied().collect()
}

/// The upper bounds of the peaks of the tests.
fn upper_bounds() -> Vec<f32> {
    peaks().iter().skip(1).step_by(2).copied().collect()
}

/// The track of the tests, as the panels hand it to the studio.
fn track(track_id: TrackId, content_hash: &str) -> LoadedTrack {
    LoadedTrack {
        path: std::path::PathBuf::from("/music/blue-monday.flac"),
        title: "Blue Monday".to_string(),
        artist: "Artist".to_string(),
        bpm: Some(120.0),
        key: None,
        track_id: Some(track_id),
        content_hash: Some(content_hash.to_string()),
        loudness: LoudnessMeasurement::none(),
    }
}

/// A studio that knows the library of the tests.
fn studio(library_path: &std::path::Path) -> DjState {
    let mut state = DjState::without_engine();
    state.set_library_path(library_path.to_path_buf());
    state
}

#[test]
fn the_cached_waveform_is_on_the_deck_right_after_the_track_is_loaded() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    Library::open(&library_path)
        .expect("the library opens")
        .set_waveform_peaks(track_id, CONTENT_HASH, &peaks(), 44_100)
        .expect("the waveform is stored");

    let mut state = studio(&library_path);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(track_id, CONTENT_HASH),
        },
    );

    let cached = state
        .deck(DECK_A)
        .peaks
        .as_ref()
        .expect("the waveform is on the deck at once");
    assert_eq!(cached.peaks_min, lower_bounds());
    assert_eq!(cached.peaks_max, upper_bounds());
}

#[test]
fn a_waveform_of_another_version_of_the_file_is_ignored() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    Library::open(&library_path)
        .expect("the library opens")
        .set_waveform_peaks(track_id, CONTENT_HASH, &peaks(), 44_100)
        .expect("the waveform is stored");

    let mut state = studio(&library_path);

    // The file changed since the waveform was computed: the cache does
    // not belong to it any more.
    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(track_id, "hash-of-another-file"),
        },
    );

    assert!(
        state.deck(DECK_A).peaks.is_none(),
        "a stale waveform must not be drawn"
    );
}

#[test]
fn a_track_without_a_cached_waveform_waits_for_its_own_extraction() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    let mut state = studio(&library_path);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(track_id, CONTENT_HASH),
        },
    );

    assert!(state.deck(DECK_A).peaks.is_none());
}

#[test]
fn a_waveform_of_another_resolution_is_ignored() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    // The cache was measured with another resolution: the studio draws
    // the waveform of its own resolution and measures the file again.
    let coarse = [-0.5_f32, 0.5, -1.0, 1.0];
    Library::open(&library_path)
        .expect("the library opens")
        .set_waveform_peaks(track_id, CONTENT_HASH, &coarse, 44_100)
        .expect("the waveform is stored");

    let mut state = studio(&library_path);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(track_id, CONTENT_HASH),
        },
    );

    assert!(state.deck(DECK_A).peaks.is_none());
}

#[test]
fn the_waveform_of_a_deck_is_stored_when_the_extraction_is_done() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let (library_path, track_id) = library_with_track(dir.path());

    let mut state = studio(&library_path);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track(track_id, CONTENT_HASH),
        },
    );

    let request = state
        .waveform_request(DECK_A)
        .expect("the deck waits for the waveform of its track");

    let _ = update(
        &mut state,
        DjMessage::Background(BackgroundMessage::WaveformReady {
            request,
            peaks: Some(phairdj_audio::WaveformPeaks {
                peaks_min: lower_bounds(),
                peaks_max: upper_bounds(),
            }),
        }),
    );

    let stored = Library::open(&library_path)
        .expect("the library opens")
        .waveform_peaks_for_track(track_id, CONTENT_HASH)
        .expect("the waveform is read");

    let (stored_peaks, _sample_rate) = stored.expect("the waveform is there");
    assert_eq!(stored_peaks, peaks());
}
