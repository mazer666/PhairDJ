// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/test_support.rs — the helpers the tests of the studio share.
//!
//! The helpers live in their own module so that every test module of the
//! studio works with the same library and the same track: the tests
//! that store something in the library must not each build their own
//! database.

use std::path::{Path, PathBuf};

use phairdj_audio::WaveformPeaks;
use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, Library, StemsState, Track};

use super::{DeckState, DjState, LoadedTrack, LoudnessMeasurement, DECK_A, PHRASE_BARS};

/// The file of the track of the tests.
pub const TRACK_PATH: &str = "/music/blue-monday.flac";

/// The hash of the content of the track of the tests.
pub const CONTENT_HASH: &str = "hash-of-blue-monday";

/// The sample rate of the test tracks.
pub const RATE: u32 = 44_100;

/// The tempo of the test tracks.
pub const BPM: f32 = 120.0;

/// The number of peaks of a test track.
pub const BINS: usize = 2_000;

/// The profile of a track with the classic form of a dance track.
///
/// The profile holds one value per phrase: the value is the amplitude
/// of the waveform inside that phrase.
pub fn classic_profile() -> Vec<f32> {
    vec![0.10, 1.00, 0.08, 0.90, 0.12]
}

/// A deck with a track whose waveform has the given energy profile.
///
/// The deck carries a beatgrid of the tempo of the tests, so the
/// detection of the phrases can run on it.
pub fn deck_with_profile(profile: &[f32]) -> DeckState {
    let mut deck = DeckState::with_pitch_range(DECK_A, 8.0);

    let seconds_per_phrase = PHRASE_BARS as f32 * 4.0 * 60.0 / BPM;
    let total_seconds = seconds_per_phrase * profile.len() as f32;

    deck.bpm = BPM;
    deck.first_beat_frame = Some(0);
    deck.sample_rate = RATE;
    deck.total_frames = (total_seconds * RATE as f32) as u64;
    deck.peaks = Some(peaks_of_profile(profile));

    deck
}

/// The waveform of a track with the given energy profile.
pub fn peaks_of_profile(profile: &[f32]) -> WaveformPeaks {
    let bins_per_phrase = BINS / profile.len().max(1);

    let mut peaks_min = Vec::with_capacity(BINS);
    let mut peaks_max = Vec::with_capacity(BINS);

    for bin in 0..BINS {
        let phrase = bin / bins_per_phrase;
        let amplitude = profile.get(phrase).copied().unwrap_or(0.0);

        peaks_min.push(-amplitude);
        peaks_max.push(amplitude);
    }

    WaveformPeaks {
        peaks_min,
        peaks_max,
    }
}

/// A library in a temporary directory with one track in it.
///
/// The library is closed before it is returned: the studio opens the
/// database itself, exactly as the application does.
pub fn library_with_track(directory: &Path) -> (PathBuf, TrackId) {
    let path = directory.join("library.db");
    let library = Library::open(&path).expect("the library opens");

    let track = Track {
        id: TrackId::new(),
        path: TRACK_PATH.to_string(),
        rel_path: None,
        title: Some("Blue Monday".to_string()),
        artist: Some("Artist".to_string()),
        album: None,
        duration_ms: Some(180_000),
        bpm: None,
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: AnalysisState::Pending,
        stems_state: StemsState::Pending,
        content_hash: Some(CONTENT_HASH.to_string()),
        file_size_bytes: None,
        file_mtime_ms: None,
        loudness_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
        notes: None,
    };

    let track_id = library.insert_track(&track).expect("the track is stored");
    (path, track_id)
}

/// A studio that knows the library of the tests.
pub fn studio_with_library(library_path: &Path, track_id: TrackId) -> DjState {
    let mut state = DjState::without_engine();
    state.set_library_path(library_path.to_path_buf());
    state.deck_mut(DECK_A).unwrap().track_id = Some(track_id);
    state
}

/// A track the studio can load onto a deck.
///
/// The track is not in the library: the studio measures it itself.
pub fn loaded_track(path: &str) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from(path),
        title: "Blue Monday".to_string(),
        artist: "Artist".to_string(),
        bpm: Some(BPM),
        key: None,
        track_id: None,
        content_hash: None,
        loudness: LoudnessMeasurement::none(),
    }
}
