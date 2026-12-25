// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! platter.rs — Integration tests of the jog bend and the vinyl brake against
//! the real native library (`libphairdj_audio`).
//!
//! The tests drive the public `phairdj_audio::Engine` API and therefore
//! exercise the whole path: Rust facade → `extern "C"` binding → C++ engine.
//! No mock and no stub is involved; the shared library is linked dynamically
//! by `build.rs`.
//!
//! The engine is created with the default configuration.  On a machine
//! without an audio device the native engine still starts (the output
//! backend is skipped) and the control path stays fully functional, so
//! these tests also run in a headless sandbox.
//!
//! The blocks are rendered with a pause between them, like the audio
//! callback does it: the producer refills the ring buffers on its own
//! schedule, and a test that renders faster than real time would drain the
//! ring buffer faster than it is refilled.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use phairdj_audio::{BridgeError, Engine, EngineConfig};

const SAMPLE_RATE: u32 = 44_100;

/// Length of the test track (2 s).
const TRACK_FRAMES: u32 = 2 * SAMPLE_RATE;

/// Frames per rendered block.
const BLOCK_FRAMES: u32 = 256;

/// Create an engine for the tests.
fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("engine creation must succeed")
}

/// Write a 16-bit PCM stereo WAV file with a constant level.
fn write_dc_wav(path: &Path, frames: u32) {
    let mut data = Vec::with_capacity(frames as usize * 4);
    for _ in 0..frames {
        data.extend_from_slice(&8000i16.to_le_bytes());
        data.extend_from_slice(&8000i16.to_le_bytes());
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
fn test_track() -> PathBuf {
    let dir = std::env::temp_dir().join("phairdj_platter_tests");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    let path = dir.join("platter_track.wav");
    if !path.exists() {
        write_dc_wav(&path, TRACK_FRAMES);
    }
    path
}

/// Render one block of the master output.
fn render(engine: &Engine) {
    engine
        .render_block(BLOCK_FRAMES)
        .expect("the offline render must succeed");
}

/// Render `blocks` blocks, paced like the audio callback does it.
fn render_paced(engine: &Engine, blocks: u32) {
    for _ in 0..blocks {
        render(engine);
        thread::sleep(Duration::from_millis(5));
    }
}

// ---------------------------------------------------------------------------
// The jog bend
// ---------------------------------------------------------------------------

#[test]
fn the_jog_bend_is_accepted_and_read_back() {
    let engine = engine();

    // The jog bend is neutral by default.
    assert!((engine.jog_bend(0) - 1.0).abs() < 1e-6);
    assert!((engine.jog_bend(1) - 1.0).abs() < 1e-6);

    assert!(engine.set_jog_bend(0, 1.25).is_ok());
    assert!((engine.jog_bend(0) - 1.25).abs() < 1e-6);

    // The two decks are independent.
    assert!(engine.set_jog_bend(1, 0.75).is_ok());
    assert!((engine.jog_bend(1) - 0.75).abs() < 1e-6);
    assert!((engine.jog_bend(0) - 1.25).abs() < 1e-6);

    // The bend is clamped to the accepted range.
    assert!(engine.set_jog_bend(0, 9.0).is_ok());
    assert!((engine.jog_bend(0) - 1.5).abs() < 1e-6);
    assert!(engine.set_jog_bend(0, 0.01).is_ok());
    assert!((engine.jog_bend(0) - 0.5).abs() < 1e-6);
}

#[test]
fn an_invalid_deck_index_is_refused() {
    let engine = engine();

    assert!(matches!(
        engine.set_jog_bend(9, 1.2),
        Err(BridgeError::InvalidArg)
    ));
    assert!((engine.jog_bend(9) - 1.0).abs() < 1e-6);
}

#[test]
fn the_jog_bend_leaves_the_tempo_ratio_alone() {
    let engine = engine();

    engine.set_tempo_ratio(0, 1.2);
    assert!(engine.set_jog_bend(0, 1.5).is_ok());

    // The tempo ratio of the user keeps its value.
    assert!((engine.get_tempo_ratio(0) - 1.2).abs() < 1e-5);

    // The jog bend goes back to neutral, the tempo ratio stays where it is.
    assert!(engine.set_jog_bend(0, 1.0).is_ok());
    assert!((engine.get_tempo_ratio(0) - 1.2).abs() < 1e-5);
    assert!((engine.jog_bend(0) - 1.0).abs() < 1e-6);
}

// ---------------------------------------------------------------------------
// The vinyl brake
// ---------------------------------------------------------------------------

#[test]
fn a_deck_that_does_not_play_cannot_be_braked() {
    let engine = engine();

    assert!(matches!(
        engine.vinyl_brake(0, 200),
        Err(BridgeError::NotReady)
    ));
    assert!(!engine.is_vinyl_braking(0));
}

#[test]
fn an_invalid_deck_index_is_refused_by_the_brake() {
    let engine = engine();

    assert!(matches!(
        engine.vinyl_brake(9, 200),
        Err(BridgeError::InvalidArg)
    ));
    assert!(!engine.is_vinyl_braking(9));
}

#[test]
fn the_vinyl_brake_pauses_the_deck() {
    let engine = engine();
    let track = test_track();
    assert!(engine.load(0, &track).is_ok());
    assert!(engine.play(0).is_ok());

    // The brake lasts 200 ms.
    assert!(engine.vinyl_brake(0, 200).is_ok());

    // The ramp runs and the deck stops on its own.
    let mut stopped = false;
    for _ in 0..400 {
        render_paced(&engine, 1);
        if !engine.is_playing(0) {
            stopped = true;
            break;
        }
    }
    assert!(stopped, "the brake must pause the deck");
    assert!(!engine.is_vinyl_braking(0));
}

#[test]
fn the_deck_plays_again_after_the_brake() {
    let engine = engine();
    let track = test_track();
    assert!(engine.load(0, &track).is_ok());
    assert!(engine.play(0).is_ok());
    assert!(engine.vinyl_brake(0, 100).is_ok());

    for _ in 0..400 {
        render_paced(&engine, 1);
        if !engine.is_playing(0) {
            break;
        }
    }
    assert!(!engine.is_playing(0));

    // The ramp was reset: the deck plays at the normal speed again.
    assert!(engine.play(0).is_ok());
    render_paced(&engine, 2);
    assert!(engine.is_playing(0));
    assert!(!engine.is_vinyl_braking(0));
}
