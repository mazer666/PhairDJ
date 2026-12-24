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

use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, Library, StemsState, Track};

use super::{DjState, DECK_A};

/// The file of the track of the tests.
pub const TRACK_PATH: &str = "/music/blue-monday.flac";

/// The hash of the content of the track of the tests.
pub const CONTENT_HASH: &str = "hash-of-blue-monday";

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
