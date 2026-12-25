// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the cache section of the settings panel.
//!
//! They cover the two actions the section offers: the reading of the
//! numbers and the clear of the waveform cache.  The clear asks twice,
//! and the second test shows that nothing is deleted before the user
//! answers.

use std::path::{Path, PathBuf};

use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, Library, StemsState, Track};

use super::*;

/// The paths of a start-up in a temporary directory.
fn temp_paths(directory: &Path) -> BootstrapPaths {
    BootstrapPaths {
        settings_file: directory.join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.join("data").join("library.db"),
        cache_root: directory.join("cache"),
    }
}

/// A track for the list.
fn track(title: &str) -> Track {
    Track {
        id: TrackId::new(),
        path: format!("/music/{title}.flac"),
        rel_path: None,
        title: Some(title.to_string()),
        artist: Some("Artist".to_string()),
        album: None,
        duration_ms: Some(180_000),
        bpm: None,
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: AnalysisState::Pending,
        stems_state: StemsState::Pending,
        content_hash: Some(format!("hash-{title}")),
        file_size_bytes: None,
        file_mtime_ms: None,
        loudness_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
        notes: None,
    }
}

/// A library with one track and a cached waveform.
fn library_with_waveform(paths: &BootstrapPaths) -> TrackId {
    let library = Library::open(&paths.library_db).expect("the library opens");
    let track = track("Blue Monday");
    let id = library.insert_track(&track).expect("the track is stored");
    library
        .set_waveform_peaks(id, "hash-1", &[0.5, -0.5, 0.25, -0.25], 44_100)
        .expect("the waveform is stored");
    id
}

#[test]
fn the_refresh_fills_the_readout_of_the_panel() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let paths = temp_paths(directory.path());
    library_with_waveform(&paths);

    let mut state = bootstrap_with(&paths);
    // The numbers are not known before the user asks for them.
    assert!(state.cache_stats.is_none());

    let _ = update(&mut state, Message::RefreshCacheStats);

    let stats = state.cache_stats.expect("the numbers are read");
    assert_eq!(stats.total_tracks, 1);
    assert_eq!(stats.cached_waveforms, 1);
    assert!(stats.waveform_bytes > 0);
    assert_eq!(stats.cached_phrases, 0);
    assert_eq!(stats.cached_beatgrids, 0);
    // The waveform of the library is the one the panel counts.
    assert_eq!(library_waveform_count(&paths), 1);
}

#[test]
fn the_clear_needs_a_confirmation_before_it_deletes_anything() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let paths = temp_paths(directory.path());
    library_with_waveform(&paths);

    let mut state = bootstrap_with(&paths);
    let _ = update(&mut state, Message::RefreshCacheStats);
    assert_eq!(
        state
            .cache_stats
            .expect("the numbers are read")
            .cached_waveforms,
        1
    );

    // The first step only asks.
    let _ = update(&mut state, Message::RequestClearWaveformCache);
    assert!(state.cache_clear_confirmed);
    assert_eq!(library_waveform_count(&paths), 1);

    // The user keeps the cache.
    let _ = update(&mut state, Message::CancelClearWaveformCache);
    assert!(!state.cache_clear_confirmed);
    assert_eq!(library_waveform_count(&paths), 1);
}

#[test]
fn the_confirmed_clear_empties_the_waveform_cache_and_keeps_the_tracks() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let paths = temp_paths(directory.path());
    library_with_waveform(&paths);

    let mut state = bootstrap_with(&paths);
    let _ = update(&mut state, Message::RefreshCacheStats);

    let _ = update(&mut state, Message::RequestClearWaveformCache);
    let _ = update(&mut state, Message::ConfirmClearWaveformCache);

    // The panel asks no more, and the numbers show the empty cache.
    assert!(!state.cache_clear_confirmed);
    let stats = state.cache_stats.expect("the numbers are read");
    assert_eq!(stats.cached_waveforms, 0);
    assert_eq!(stats.waveform_bytes, 0);
    assert_eq!(stats.total_tracks, 1);

    // The track of the user is still in the library.
    let library = Library::open(&paths.library_db).expect("the library opens");
    assert_eq!(library.count().expect("the tracks are counted"), 1);
    assert_eq!(library_waveform_count(&paths), 0);

    // The panel tells the user what the clear did.
    let notice = state
        .cache_notice
        .clone()
        .expect("the panel reports the clear");
    assert!(notice.contains("was cleared"), "{notice}");
    assert!(notice.contains('1'), "{notice}");
}

#[test]
fn the_refresh_keeps_the_report_of_the_last_action() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let paths = temp_paths(directory.path());
    library_with_waveform(&paths);

    let mut state = bootstrap_with(&paths);
    let _ = update(&mut state, Message::RefreshCacheStats);
    let _ = update(&mut state, Message::RequestClearWaveformCache);
    let _ = update(&mut state, Message::ConfirmClearWaveformCache);

    let report = state
        .cache_notice
        .clone()
        .expect("the panel reports the clear");

    let _ = update(&mut state, Message::RefreshCacheStats);

    assert_eq!(state.cache_notice, Some(report));
}

/// The number of the waveforms in the library of the paths.
fn library_waveform_count(paths: &BootstrapPaths) -> usize {
    let library = Library::open(&paths.library_db).expect("the library opens");
    library
        .cache_stats()
        .expect("the numbers are read")
        .cached_waveforms
}

/// The stem cache of the paths, with the stems of one track in it.
///
/// The stems of the studio live in a folder per track; the four files
/// of the track are the separated stems.
fn stem_cache_with_track(paths: &BootstrapPaths) -> PathBuf {
    let stems = paths.cache_root.join("stems");
    let track = stems.join("11111111-1111-1111-1111-111111111111");
    std::fs::create_dir_all(&track).expect("the folder of the stems is created");

    for name in ["vocals.flac", "drums.flac", "bass.flac", "other.flac"] {
        std::fs::write(track.join(name), [0_u8; 32]).expect("the stem is written");
    }

    stems
}

#[test]
fn the_stem_clear_needs_a_confirmation_before_it_deletes_anything() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let paths = temp_paths(directory.path());
    library_with_waveform(&paths);
    let stems = stem_cache_with_track(&paths);

    let mut state = bootstrap_with(&paths);
    let _ = update(&mut state, Message::RefreshCacheStats);
    assert!(state.stems_cache_bytes > 0);

    // The first step only asks.
    let _ = update(&mut state, Message::RequestClearStemCache);
    assert!(state.stems_cache_clear_confirmed);
    assert!(stems.exists());

    // The user keeps the stems.
    let _ = update(&mut state, Message::CancelClearStemCache);
    assert!(!state.stems_cache_clear_confirmed);
    assert!(stems.exists());
    assert_eq!(state.stems_cache_bytes, 4 * 32);
}

#[test]
fn the_confirmed_stem_clear_empties_the_stem_cache_and_keeps_the_library() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let paths = temp_paths(directory.path());
    library_with_waveform(&paths);
    let stems = stem_cache_with_track(&paths);

    let mut state = bootstrap_with(&paths);
    let _ = update(&mut state, Message::RefreshCacheStats);

    let _ = update(&mut state, Message::RequestClearStemCache);
    let _ = update(&mut state, Message::ConfirmClearStemCache);

    // The panel asks no more, and the readout shows the empty cache.
    assert!(!state.stems_cache_clear_confirmed);
    assert_eq!(state.stems_cache_bytes, 0);
    assert_eq!(
        std::fs::read_dir(&stems)
            .expect("the cache is read")
            .count(),
        0
    );

    // The library of the user is untouched.
    let library = Library::open(&paths.library_db).expect("the library opens");
    assert_eq!(library.count().expect("the tracks are counted"), 1);
    assert_eq!(library_waveform_count(&paths), 1);

    // The panel tells the user what the clear did.
    let notice = state
        .cache_notice
        .clone()
        .expect("the panel reports the clear");
    assert!(notice.contains("was cleared"), "{notice}");
}

#[test]
fn the_stem_clear_keeps_the_files_that_are_no_stems() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let paths = temp_paths(directory.path());
    let stems = stem_cache_with_track(&paths);
    let other = stems.join("notes.txt");
    std::fs::write(&other, b"keep me").expect("the file is written");

    let mut state = bootstrap_with(&paths);
    let _ = update(&mut state, Message::RequestClearStemCache);
    let _ = update(&mut state, Message::ConfirmClearStemCache);

    assert!(other.is_file(), "a file that is no stem stays");
    assert_eq!(
        state.stems_cache_bytes,
        other.metadata().expect("the size").len()
    );
}
