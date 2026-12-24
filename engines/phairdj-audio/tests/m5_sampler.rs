// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! m5_sampler.rs — Integration tests of the performance sampler against the
//! real native library (`libphairdj_audio`).
//!
//! The tests drive the public `phairdj_audio::Engine` API and therefore
//! exercise the whole path: Rust facade → `extern "C"` binding → C++ engine.
//! No mock and no stub is involved; the shared library is linked dynamically
//! by `build.rs`.
//!
//! The engine is created with the default configuration.  On a machine with
//! an audio device the output callback runs at the same time as the test
//! and consumes the pads; the test signals are therefore constant, so the
//! expectations do not depend on the playback position.

use std::path::{Path, PathBuf};

use phairdj_audio::{BridgeError, Engine, EngineConfig, SAMPLER_SLOT_COUNT};

/// Sample rate of the engine and of the test signals.
const SAMPLE_RATE: u32 = 44_100;

/// Frames of the short test sample (0.1 s).
const SHORT_FRAMES: u32 = SAMPLE_RATE / 10;

/// Frames of the long test sample (2 s).
const LONG_FRAMES: u32 = 2 * SAMPLE_RATE;

/// Frames per rendered block.
const BLOCK_FRAMES: u32 = 256;

/// Level of the test signal.
const LEVEL: i16 = 8_000;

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

/// A test sample in a temporary directory.
fn test_sample(name: &str, frames: u32) -> PathBuf {
    let dir = std::env::temp_dir().join("phairdj_sampler_tests");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    let path = dir.join(name);
    if !path.exists() {
        write_dc_wav(&path, frames, LEVEL);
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
fn a_sample_is_loaded_and_triggered() {
    let engine = engine();
    let path = test_sample("sampler_trigger.wav", LONG_FRAMES);

    assert!(engine.load_sample(0, &path).is_ok());
    assert!(!engine.is_sample_playing(0));

    assert!(engine.trigger_sample(0).is_ok());
    assert!(engine.is_sample_playing(0));

    // The pad reaches the master output.
    let block = engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed");
    assert!(
        peak(&block) > 0.1,
        "the sampler must be audible in the master output"
    );
}

#[test]
fn a_stopped_pad_is_silent() {
    let engine = engine();
    let path = test_sample("sampler_stop.wav", LONG_FRAMES);

    assert!(engine.load_sample(0, &path).is_ok());
    assert!(engine.trigger_sample(0).is_ok());

    let block = engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed");
    assert!(peak(&block) > 0.1);

    assert!(engine.stop_sample(0).is_ok());
    assert!(!engine.is_sample_playing(0));

    let block = engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed");
    assert!(peak(&block) < 1e-6, "a stopped pad must be silent");
}

#[test]
fn a_one_shot_pad_stops_at_the_end_of_the_sample() {
    let engine = engine();
    let path = test_sample("sampler_oneshot.wav", SHORT_FRAMES);

    assert!(engine.load_sample(0, &path).is_ok());
    assert!(engine.trigger_sample(0).is_ok());

    // Render until the pad has played the whole sample.
    let mut playing = true;
    for _ in 0..64 {
        engine
            .render_block(BLOCK_FRAMES)
            .expect("the render must succeed");
        playing = engine.is_sample_playing(0);
        if !playing {
            break;
        }
    }
    assert!(
        !playing,
        "a one-shot pad must stop at the end of its sample"
    );
}

#[test]
fn a_looping_pad_keeps_playing() {
    let engine = engine();
    let path = test_sample("sampler_loop.wav", SHORT_FRAMES);

    assert!(engine.load_sample(0, &path).is_ok());
    assert!(engine.set_sample_loop(0, true).is_ok());
    assert!(engine.trigger_sample(0).is_ok());

    // More blocks than the sample holds: the pad must wrap instead of stopping.
    for _ in 0..8 {
        engine
            .render_block(BLOCK_FRAMES)
            .expect("the render must succeed");
    }
    assert!(
        engine.is_sample_playing(0),
        "a looping pad must keep playing"
    );
}

#[test]
fn the_gain_is_clamped_to_the_accepted_range() {
    let engine = engine();
    let path = test_sample("sampler_gain.wav", LONG_FRAMES);

    assert!(engine.load_sample(0, &path).is_ok());

    // Above the maximum: the value is clamped, the call still succeeds.
    assert!(engine.set_sample_gain(0, 5.0).is_ok());
    assert!(engine.trigger_sample(0).is_ok());
    let loud = engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed");
    let loud_peak = peak(&loud);
    assert!(loud_peak > 0.1);

    // Below the minimum: the value is clamped to zero, the pad is silent.
    assert!(engine.stop_sample(0).is_ok());
    assert!(engine.set_sample_gain(0, -1.0).is_ok());
    assert!(engine.trigger_sample(0).is_ok());
    let quiet = engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed");
    assert!(peak(&quiet) < 1e-6, "a gain of zero must mute the pad");
}

#[test]
fn an_invalid_slot_is_refused() {
    let engine = engine();
    let path = test_sample("sampler_invalid.wav", LONG_FRAMES);

    assert!(matches!(
        engine.load_sample(SAMPLER_SLOT_COUNT, &path).unwrap_err(),
        BridgeError::InvalidArg
    ));
    assert!(matches!(
        engine.trigger_sample(SAMPLER_SLOT_COUNT).unwrap_err(),
        BridgeError::InvalidArg
    ));
    assert!(matches!(
        engine.stop_sample(SAMPLER_SLOT_COUNT).unwrap_err(),
        BridgeError::InvalidArg
    ));
    assert!(matches!(
        engine.set_sample_gain(SAMPLER_SLOT_COUNT, 1.0).unwrap_err(),
        BridgeError::InvalidArg
    ));
    assert!(matches!(
        engine
            .set_sample_loop(SAMPLER_SLOT_COUNT, true)
            .unwrap_err(),
        BridgeError::InvalidArg
    ));
    assert!(!engine.is_sample_playing(SAMPLER_SLOT_COUNT));
}

#[test]
fn a_missing_file_is_reported() {
    let engine = engine();
    let missing = std::env::temp_dir().join("phairdj_sampler_tests/does_not_exist.wav");

    assert!(engine.load_sample(0, &missing).is_err());
    assert!(
        matches!(engine.trigger_sample(0).unwrap_err(), BridgeError::NotReady),
        "a pad without a sample must not play"
    );
}

#[test]
fn the_pads_are_independent() {
    let engine = engine();
    let path = test_sample("sampler_independent.wav", LONG_FRAMES);

    assert!(engine.load_sample(0, &path).is_ok());
    assert!(engine.load_sample(3, &path).is_ok());

    assert!(engine.trigger_sample(0).is_ok());
    assert!(!engine.is_sample_playing(3));

    assert!(engine.trigger_sample(3).is_ok());
    assert!(engine.stop_sample(0).is_ok());
    assert!(!engine.is_sample_playing(0));
    assert!(engine.is_sample_playing(3));
}
