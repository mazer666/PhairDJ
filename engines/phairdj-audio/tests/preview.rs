// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! preview.rs — Integration tests of the library preview against the real
//! native library (`libphairdj_audio`).
//!
//! The tests drive the public `phairdj_audio::Engine` API and therefore
//! exercise the whole path: Rust facade → `extern "C"` binding → C++ engine.
//! No mock and no stub is involved; the shared library is linked dynamically
//! by `build.rs`.
//!
//! The engine is created with the default configuration.  On a machine with
//! an audio device the output callback runs at the same time as the test and
//! consumes the preview; the test signals are therefore constant, so the
//! expectations do not depend on the playback position.

use std::path::{Path, PathBuf};

use phairdj_audio::{BridgeError, Engine, EngineConfig};

/// Sample rate of the engine and of the test signals.
const SAMPLE_RATE: u32 = 44_100;

/// Frames of the test track (2 s).
const LONG_FRAMES: u32 = 2 * SAMPLE_RATE;

/// Frames per rendered block.
const BLOCK_FRAMES: u32 = 256;

/// Level of the first test track.
const LEVEL_A: i16 = 8_000;

/// Level of the second test track.
const LEVEL_B: i16 = 16_000;

/// Create an engine for the tests.
fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("engine creation must succeed")
}

/// Write a 16-bit PCM stereo WAV file with a constant level.
fn write_dc_wav(path: &Path, frames: u32, level: i16) {
    let mut data = Vec::with_capacity(frames as usize * 4);
    for _ in 0..frames {
        data.extend_from_slice(&level.to_le_bytes());
        data.extend_from_slice(&level.to_le_bytes());
    }

    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);

    std::fs::write(path, wav).expect("the audio file must be writable");
}

/// A test track in a temporary directory.
fn test_track(name: &str, level: i16) -> PathBuf {
    let dir = std::env::temp_dir().join("phairdj_preview_tests");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    let path = dir.join(name);
    if !path.exists() {
        write_dc_wav(&path, LONG_FRAMES, level);
    }
    path
}

/// Peak level of a rendered block.
fn peak(block: &[f32]) -> f32 {
    block.iter().fold(0.0f32, |acc, s| acc.max(s.abs()))
}

// ---------------------------------------------------------------------------
// The API
// ---------------------------------------------------------------------------

#[test]
fn a_preview_plays_on_the_cue_bus_and_not_in_the_house_output() {
    let engine = engine();
    let path = test_track("preview_cue.wav", LEVEL_A);

    assert!(!engine.is_previewing());
    assert!(engine.start_preview(&path).is_ok());
    assert!(engine.is_previewing());

    // The preview is audible in the cue bus …
    let cue = engine
        .render_cue_block(BLOCK_FRAMES)
        .expect("the cue render must succeed");
    assert!(
        peak(&cue) > 0.1,
        "the preview must be audible on the cue bus"
    );

    // … and it never reaches the house output.
    let master = engine
        .render_block(BLOCK_FRAMES)
        .expect("the master render must succeed");
    assert!(
        peak(&master) < 1e-6,
        "the preview must not reach the house output"
    );
}

#[test]
fn a_stopped_preview_is_silent_at_once() {
    let engine = engine();
    let path = test_track("preview_stop.wav", LEVEL_A);

    assert!(engine.start_preview(&path).is_ok());

    let cue = engine
        .render_cue_block(BLOCK_FRAMES)
        .expect("the cue render must succeed");
    assert!(peak(&cue) > 0.1);

    engine.stop_preview();
    assert!(!engine.is_previewing());

    let cue = engine
        .render_cue_block(BLOCK_FRAMES)
        .expect("the cue render must succeed");
    assert!(peak(&cue) < 1e-6, "a stopped preview must be silent");
}

#[test]
fn a_new_preview_replaces_the_running_one() {
    let engine = engine();
    let first = test_track("preview_first.wav", LEVEL_A);
    let second = test_track("preview_second.wav", LEVEL_B);

    assert!(engine.start_preview(&first).is_ok());
    assert!(engine.start_preview(&second).is_ok());
    assert!(engine.is_previewing());

    // The second track plays: the level of the first one is gone.
    let cue = engine
        .render_cue_block(BLOCK_FRAMES)
        .expect("the cue render must succeed");
    let level = peak(&cue);
    assert!(
        level > 0.2,
        "the new preview must replace the running one, got {level}"
    );
    assert!(
        level < 0.6,
        "the new preview must replace the running one, got {level}"
    );
}

#[test]
fn a_missing_file_is_reported() {
    let engine = engine();
    let missing = std::env::temp_dir().join("phairdj_preview_tests/does_not_exist.wav");

    assert!(matches!(
        engine.start_preview(&missing).unwrap_err(),
        BridgeError::Io
    ));
    assert!(!engine.is_previewing());

    let cue = engine
        .render_cue_block(BLOCK_FRAMES)
        .expect("the cue render must succeed");
    assert!(peak(&cue) < 1e-6, "a failed preview must stay silent");
}
