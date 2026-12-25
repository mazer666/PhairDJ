// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/preview_tests.rs — the tests of the preview of the library.
//!
//! The tests drive the real engine: a preview is started on the cue bus
//! of the engine and the studio answers what the engine says.  No mock
//! and no stub is involved.

use std::path::{Path, PathBuf};

use phairdj_audio::{Engine, EngineConfig};
use phairdj_core::TrackId;

use super::*;

/// The sample rate of the test signals.
const RATE: u32 = 44_100;

/// The frames of the test track (2 s).
const FRAMES: u32 = 2 * RATE;

/// A studio with an engine that runs without an audio device.
fn studio() -> DjState {
    let engine = Engine::new(EngineConfig::default()).expect("the engine starts");
    DjState::around(engine)
}

/// A 16-bit PCM stereo WAV file with a constant level.
fn write_wav(path: &Path) {
    let mut data = Vec::with_capacity(FRAMES as usize * 4);
    for _ in 0..FRAMES {
        data.extend_from_slice(&8_000i16.to_le_bytes());
        data.extend_from_slice(&8_000i16.to_le_bytes());
    }

    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);

    std::fs::write(path, wav).expect("the test file is writable");
}

/// A track of the library that can be previewed.
fn previewable(directory: &Path) -> (TrackId, PathBuf) {
    let path = directory.join("preview.wav");
    write_wav(&path);

    (TrackId::new(), path)
}

#[test]
fn a_preview_starts_on_the_cue_bus_and_the_studio_knows_it() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let (track_id, path) = previewable(directory.path());
    let mut state = studio();

    assert!(!state.is_previewing());

    state.toggle_preview(track_id, path.clone());

    assert_eq!(state.previewing_track(), Some(track_id));
    assert!(state.engine_is_previewing());
    assert!(state
        .dispatched
        .contains(&EngineCommand::StartPreview { path: path.clone() }));
}

#[test]
fn the_second_click_stops_the_preview() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let (track_id, path) = previewable(directory.path());
    let mut state = studio();

    state.toggle_preview(track_id, path.clone());
    state.toggle_preview(track_id, path);

    assert_eq!(state.previewing_track(), None);
    assert!(!state.engine_is_previewing());
    assert!(state.dispatched.contains(&EngineCommand::StopPreview));
}

#[test]
fn a_track_that_is_loaded_onto_a_deck_stops_the_preview() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let (track_id, path) = previewable(directory.path());
    let mut state = studio();

    state.toggle_preview(track_id, path.clone());
    assert!(state.is_previewing());

    let track = LoadedTrack {
        path,
        title: "Preview".to_string(),
        artist: "Artist".to_string(),
        bpm: None,
        key: None,
        track_id: Some(track_id),
        content_hash: None,
        loudness: LoudnessMeasurement::none(),
    };

    let _ = crate::dj::update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track,
        },
    );

    assert_eq!(state.previewing_track(), None);
    assert!(!state.engine_is_previewing());
}

#[test]
fn a_preview_that_ends_by_itself_clears_the_state_of_the_studio() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let (track_id, path) = previewable(directory.path());
    let mut state = studio();

    state.toggle_preview(track_id, path);
    assert_eq!(state.previewing_track(), Some(track_id));

    // The engine says that no preview runs any more: the preview ended
    // by itself.
    let mut snapshot = EngineSnapshot::absent();
    snapshot.engine_present = true;
    snapshot.engine_running = true;
    snapshot.previewing = false;

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.previewing_track(), None);
}

#[test]
fn a_studio_without_an_engine_says_that_there_is_no_preview() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let (track_id, path) = previewable(directory.path());
    let mut state = DjState::without_engine();

    state.toggle_preview(track_id, path);

    assert_eq!(state.previewing_track(), None);
    assert!(state.notice.is_some());
}
