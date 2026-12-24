// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! m5_slip.rs — Integration tests of the slip mode against the real native
//! library (`libphairdj_audio`).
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
//! loop region faster than it is refilled.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use phairdj_audio::{BridgeError, Engine, EngineConfig};

const SAMPLE_RATE: u32 = 44_100;

/// Length of the test track (2 s).
const TRACK_FRAMES: u32 = 2 * SAMPLE_RATE;

/// Length of the tight loop region (0.1 s).
const LOOP_FRAMES: u64 = (SAMPLE_RATE / 10) as u64;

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
    let dir = std::env::temp_dir().join("phairdj_slip_tests");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    let path = dir.join("slip_track.wav");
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
// The API
// ---------------------------------------------------------------------------

#[test]
fn the_slip_mode_is_accepted_and_read_back() {
    let engine = engine();

    // The slip mode is off by default.
    assert!(!engine.slip_enabled(0));
    assert!(!engine.slip_enabled(1));

    assert!(engine.set_slip(0, true).is_ok());
    assert!(engine.slip_enabled(0));
    // The two decks are independent.
    assert!(!engine.slip_enabled(1));

    assert!(engine.set_slip(0, false).is_ok());
    assert!(!engine.slip_enabled(0));
}

#[test]
fn an_invalid_deck_index_is_refused() {
    let engine = engine();

    assert!(matches!(
        engine.set_slip(9, true),
        Err(BridgeError::InvalidArg)
    ));
    assert!(!engine.slip_enabled(9));
    assert_eq!(engine.slip_frame(9), 0);
}

// ---------------------------------------------------------------------------
// The hidden playhead
// ---------------------------------------------------------------------------

#[test]
fn the_hidden_playhead_advances_with_the_material() {
    let engine = engine();
    let track = test_track();
    assert!(engine.load(0, &track).is_ok());
    assert!(engine.play(0).is_ok());

    assert!(engine.set_slip(0, true).is_ok());
    render_paced(&engine, 4);

    let slip = engine.slip_frame(0);
    assert!(
        slip > 0,
        "the hidden playhead must advance with the material"
    );

    render_paced(&engine, 4);
    assert!(
        engine.slip_frame(0) > slip,
        "the hidden playhead must keep advancing"
    );
}

#[test]
fn leaving_the_loop_snaps_the_playhead_to_the_hidden_playhead() {
    let engine = engine();
    let track = test_track();
    assert!(engine.load(0, &track).is_ok());
    assert!(engine.play(0).is_ok());

    // The deck repeats the first tenth of the track.
    assert!(engine.set_loop(0, 0, LOOP_FRAMES, true).is_ok());
    assert!(engine.set_slip(0, true).is_ok());

    render_paced(&engine, 20);

    let hidden = engine.slip_frame(0);
    assert!(
        hidden > LOOP_FRAMES,
        "the hidden playhead must be ahead of the loop region"
    );

    // The loop is left: the playhead snaps to the hidden playhead.
    assert!(engine.clear_loop(0).is_ok());
    render(&engine);

    let position = engine.position(0);
    assert!(
        position > LOOP_FRAMES,
        "the playhead must have left the loop region"
    );
    assert_eq!(
        position,
        engine.slip_frame(0),
        "the playhead must sit on the hidden playhead"
    );
}

#[test]
fn releasing_the_slip_mode_snaps_the_playhead() {
    let engine = engine();
    let track = test_track();
    assert!(engine.load(0, &track).is_ok());
    assert!(engine.play(0).is_ok());

    assert!(engine.set_loop(0, 0, LOOP_FRAMES, true).is_ok());
    assert!(engine.set_slip(0, true).is_ok());

    render_paced(&engine, 20);

    let hidden = engine.slip_frame(0);
    assert!(hidden > LOOP_FRAMES);

    // The slip mode is released: the playhead snaps to the hidden playhead.
    assert!(engine.set_slip(0, false).is_ok());
    render(&engine);

    assert!(!engine.slip_enabled(0));
    let position = engine.position(0);
    assert!(
        position > LOOP_FRAMES,
        "the playhead must have left the loop region"
    );
    assert_eq!(
        position,
        engine.slip_frame(0),
        "the playhead must sit on the hidden playhead"
    );
}
