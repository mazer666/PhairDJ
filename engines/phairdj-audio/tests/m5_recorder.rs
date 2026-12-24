// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! m5_recorder.rs — Integration tests of the master mix recorder against
//! the real native library (`libphairdj_audio`).
//!
//! The tests drive the public `phairdj_audio::Engine` API and therefore
//! exercise the whole path: Rust facade → `extern "C"` binding → C++ engine.
//! No mock and no stub is involved; the shared library is linked dynamically
//! by `build.rs`.
//!
//! The engine is created with the default configuration.  On a machine with
//! an audio device the output callback runs at the same time as the test and
//! consumes the pads; the test signals are therefore constant, so the
//! expectations do not depend on the playback position.

use std::path::{Path, PathBuf};

use phairdj_audio::{BridgeError, Engine, EngineConfig};

/// Sample rate of the engine and of the test signals.
const SAMPLE_RATE: u32 = 44_100;

/// Frames of the short test sample (0.5 s).
const SAMPLE_FRAMES: u32 = SAMPLE_RATE / 2;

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
fn test_sample(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("phairdj_recorder_tests");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    let path = dir.join(name);
    if !path.exists() {
        write_dc_wav(&path, SAMPLE_FRAMES, LEVEL);
    }
    path
}

/// A path of a recording file; the file is removed before the test.
fn recording_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("phairdj_recorder_tests");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    let path = dir.join(name);
    let _ = std::fs::remove_file(&path);
    path
}

/// The header of a RIFF/WAVE file, read from the recorded file.
struct WavHeader {
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    data_bytes: u32,
    data_offset: usize,
}

/// Read the header of a WAV file.
///
/// The chunks are walked instead of being read at fixed offsets, so the test
/// does not depend on the exact layout a writer chooses.
fn read_wav_header(path: &Path) -> WavHeader {
    let bytes = std::fs::read(path).expect("the recording must exist on disk");
    assert!(
        bytes.len() > 44,
        "the recording must hold a header and audio"
    );
    assert_eq!(&bytes[0..4], b"RIFF", "the recording must be a RIFF file");
    assert_eq!(&bytes[8..12], b"WAVE", "the recording must be a WAVE file");

    let mut header = WavHeader {
        channels: 0,
        sample_rate: 0,
        bits_per_sample: 0,
        data_bytes: 0,
        data_offset: 0,
    };

    let mut offset = 12usize;
    let mut found_format = false;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;

        if id == b"fmt " {
            header.channels = u16::from_le_bytes([bytes[offset + 10], bytes[offset + 11]]);
            header.sample_rate = u32::from_le_bytes([
                bytes[offset + 12],
                bytes[offset + 13],
                bytes[offset + 14],
                bytes[offset + 15],
            ]);
            header.bits_per_sample = u16::from_le_bytes([bytes[offset + 22], bytes[offset + 23]]);
            found_format = true;
        } else if id == b"data" {
            header.data_bytes = size as u32;
            header.data_offset = offset + 8;
            break;
        }

        // The chunks are word aligned: an odd size is followed by a pad byte.
        offset += 8 + size + (size & 1);
    }

    assert!(found_format, "the recording must hold a format chunk");
    assert!(
        header.data_offset > 0,
        "the recording must hold a data chunk"
    );
    header
}

/// True when the recorded file holds a signal that is not silence.
fn has_audio_signal(path: &Path, header: &WavHeader) -> bool {
    let bytes = std::fs::read(path).expect("the recording must exist on disk");
    let end = (header.data_offset + header.data_bytes as usize).min(bytes.len());
    bytes[header.data_offset..end].iter().any(|byte| *byte != 0)
}

// ---------------------------------------------------------------------------
// The API
// ---------------------------------------------------------------------------

#[test]
fn a_recording_produces_a_readable_wav_file() {
    let engine = engine();
    let sample = test_sample("recorder_input.wav");
    let recording = recording_path("recorder_output.wav");

    assert!(engine.start_recording(&recording).is_ok());
    assert!(engine.is_recording());

    // The sampler is the shortest path to a signal on the master bus: it
    // decodes on the calling thread, so the render is deterministic.
    assert!(engine.load_sample(0, &sample).is_ok());
    assert!(engine.trigger_sample(0).is_ok());

    for _ in 0..8 {
        engine
            .render_block(BLOCK_FRAMES)
            .expect("the render must succeed");
    }
    assert!(
        engine.recorded_frames() > 0,
        "the master output must reach the recorder"
    );

    let stats = engine.stop_recording().expect("the stop must succeed");
    assert!(!engine.is_recording());
    assert_eq!(stats.sample_rate, SAMPLE_RATE);
    assert!(
        stats.frames_written > 0,
        "the recording must contain frames, got {}",
        stats.frames_written
    );
    assert_eq!(stats.dropped_frames, 0, "no frame may be dropped");

    // The file on disk is a real WAV file with the expected layout.
    let header = read_wav_header(&recording);
    assert_eq!(header.channels, 2, "the recording must be stereo");
    assert_eq!(header.sample_rate, SAMPLE_RATE);
    assert_eq!(header.bits_per_sample, 24, "the recording must be 24 bit");
    assert!(header.data_bytes > 0, "the recording must hold audio");
    assert!(
        has_audio_signal(&recording, &header),
        "the recording must not be silent"
    );
}

#[test]
fn a_second_recording_is_refused() {
    let engine = engine();
    let recording = recording_path("recorder_twice.wav");

    assert!(engine.start_recording(&recording).is_ok());
    assert!(matches!(
        engine.start_recording(&recording).unwrap_err(),
        BridgeError::NotReady
    ));
    assert!(
        engine.is_recording(),
        "the first recording must keep running"
    );

    // The refused start must not disturb the running recording.
    assert!(engine.stop_recording().is_ok());
    assert!(!engine.is_recording());
}

#[test]
fn stopping_an_idle_recorder_is_safe() {
    let engine = engine();

    let stats = engine.stop_recording().expect("the stop must be safe");
    assert_eq!(stats.frames_written, 0);
    assert_eq!(stats.dropped_frames, 0);
    assert_eq!(stats.sample_rate, SAMPLE_RATE);
    assert!(!engine.is_recording());
    assert_eq!(engine.recorded_frames(), 0);
}

#[test]
fn a_recording_can_be_started_again() {
    let engine = engine();
    let first = recording_path("recorder_restart_first.wav");
    let second = recording_path("recorder_restart_second.wav");

    assert!(engine.start_recording(&first).is_ok());
    engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed");
    let first_stats = engine.stop_recording().expect("the stop must succeed");
    assert!(first_stats.frames_written > 0);

    // A second recording must work: the buffer of the first one is
    // released and a fresh one is allocated.
    assert!(engine.start_recording(&second).is_ok());
    engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed");
    let second_stats = engine.stop_recording().expect("the stop must succeed");
    assert!(second_stats.frames_written > 0);

    assert!(first.exists(), "the first recording must stay on disk");
    assert!(second.exists(), "the second recording must be on disk");
}

#[test]
fn a_missing_target_is_reported() {
    let engine = engine();
    let missing = std::env::temp_dir().join("phairdj_recorder_tests/no_such_dir/recorder.wav");

    assert!(matches!(
        engine.start_recording(&missing).unwrap_err(),
        BridgeError::Io
    ));
    assert!(!engine.is_recording());
}
