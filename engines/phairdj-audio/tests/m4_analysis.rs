// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! m4_analysis.rs — Integration tests of the offline file analysis against
//! the real native library (`libphairdj_audio`).
//!
//! The tests write a synthetic click track to a WAV file, analyse it through
//! the public API and check three things:
//!
//!  - the tempo estimate recovers the tempo of the click track,
//!  - two consecutive runs yield a bit-identical result (AC-M4-07),
//!  - a missing file is reported as an I/O error.
//!
//! The path under test is Rust facade → `extern "C"` binding → C++ engine →
//! libsndfile → tempo detector.  No mock and no stub is involved.

use std::path::Path;

use phairdj_audio::{analyse_file, analyse_file_key, BridgeError, Engine, EngineConfig};

/// Write a 16-bit PCM stereo WAV file with a click track at `bpm`.
fn write_click_wav(path: &Path, bpm: f32, seconds: f32, sample_rate: u32) {
    let frames = (seconds * sample_rate as f32) as u64;
    let beat_frames = 60.0 / f64::from(bpm) * f64::from(sample_rate);
    let click_len = (sample_rate / 100) as usize;

    let mut mono = vec![0.0f32; frames as usize];
    let mut position = 0.0f64;
    while position < frames as f64 {
        let start = position as usize;
        for i in 0..click_len {
            if start + i >= mono.len() {
                break;
            }
            mono[start + i] = (-(i as f32) / 50.0).exp() * 0.8;
        }
        position += beat_frames;
    }

    write_stereo_wav(path, &mono, sample_rate);
}

/// Write a 16-bit PCM stereo WAV file from a mono signal.
fn write_stereo_wav(path: &Path, mono: &[f32], sample_rate: u32) {
    let mut data = Vec::with_capacity(mono.len() * 4);
    for sample in mono {
        let value = (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        data.extend_from_slice(&value.to_le_bytes());
        data.extend_from_slice(&value.to_le_bytes());
    }

    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);

    std::fs::write(path, wav).expect("the audio file must be writable");
}

/// Frequency of a MIDI note.
fn midi_to_frequency(midi: f64) -> f64 {
    440.0 * 2.0f64.powf((midi - 69.0) / 12.0)
}

/// Write a WAV file with a triad of sine tones at the given MIDI notes.
///
/// The tones have equal amplitudes, so that they weigh the same in the chroma
/// profile of the estimator.
fn write_chord_wav(path: &Path, midi_notes: &[f64], seconds: f32, sample_rate: u32) {
    let frames = (seconds * sample_rate as f32) as usize;
    let mut mono = vec![0.0f32; frames];

    const AMPLITUDE: f32 = 0.25;
    for &midi in midi_notes {
        let frequency = midi_to_frequency(midi);
        for (index, sample) in mono.iter_mut().enumerate() {
            let phase =
                2.0 * std::f64::consts::PI * frequency * index as f64 / f64::from(sample_rate);
            *sample += (AMPLITUDE as f64 * phase.sin()) as f32;
        }
    }

    write_stereo_wav(path, &mono, sample_rate);
}

/// Create a temporary directory with a click track inside.
fn click_track(dir: &Path, name: &str, bpm: f32) -> std::path::PathBuf {
    let path = dir.join(name);
    write_click_wav(&path, bpm, 20.0, 44_100);
    path
}

#[test]
fn analysis_recovers_the_tempo_of_a_click_track() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = click_track(dir.path(), "click_120.wav", 120.0);

    let analysis = analyse_file(&track).expect("the analysis must succeed");

    assert!(
        (analysis.bpm - 120.0).abs() <= 2.0,
        "the detected BPM {} must match the click track (120 BPM)",
        analysis.bpm
    );
    assert!(analysis.reliable, "the tempo estimate must be reliable");
    assert_eq!(analysis.sample_rate, 44_100);
    assert_eq!(analysis.total_frames, 44_100 * 20);
    assert!(
        analysis.first_beat_frame > 0 && analysis.first_beat_frame < 44_100,
        "the first beat {} must lie inside the first beat period",
        analysis.first_beat_frame
    );
}

#[test]
fn analysis_recovers_the_tempo_of_a_fast_click_track() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = click_track(dir.path(), "click_128.wav", 128.0);

    let analysis = analyse_file(&track).expect("the analysis must succeed");

    assert!(
        (analysis.bpm - 128.0).abs() <= 2.0,
        "the detected BPM {} must match the click track (128 BPM)",
        analysis.bpm
    );
    assert!(analysis.reliable);
}

#[test]
fn analysis_is_bit_identical_in_two_consecutive_runs() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = click_track(dir.path(), "click_deterministic.wav", 120.0);

    let first = analyse_file(&track).expect("the analysis must succeed");
    let second = analyse_file(&track).expect("the analysis must succeed");

    assert_eq!(
        first.bpm.to_bits(),
        second.bpm.to_bits(),
        "two runs must yield a bit-identical BPM"
    );
    assert_eq!(first.first_beat_frame, second.first_beat_frame);
    assert_eq!(first.sample_rate, second.sample_rate);
    assert_eq!(first.total_frames, second.total_frames);
    assert_eq!(first.reliable, second.reliable);
    assert_eq!(first, second);
}

#[test]
fn a_missing_file_is_reported_as_an_io_error() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let missing = dir.path().join("does_not_exist.wav");

    assert!(matches!(analyse_file(&missing), Err(BridgeError::Io)));
}

#[test]
fn the_engine_method_returns_the_same_analysis_as_the_free_function() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = click_track(dir.path(), "click_engine.wav", 120.0);

    let engine = Engine::new(EngineConfig::default()).expect("engine creation must succeed");
    let from_engine = engine
        .analyse_file(&track)
        .expect("the analysis must succeed");
    let from_function = analyse_file(&track).expect("the analysis must succeed");

    assert_eq!(from_engine, from_function);
}

// ---------------------------------------------------------------------------
// Musical key detection  (BPM-005)
// ---------------------------------------------------------------------------

/// Create a temporary directory with a triad inside.
fn chord_track(dir: &Path, name: &str, midi_notes: &[f64]) -> std::path::PathBuf {
    let path = dir.join(name);
    write_chord_wav(&path, midi_notes, 12.0, 44_100);
    path
}

#[test]
fn the_key_of_a_c_major_chord_is_c() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    // C4, E4, G4
    let track = chord_track(dir.path(), "c_major.wav", &[60.0, 64.0, 67.0]);

    let key = analyse_file_key(&track).expect("the key analysis must succeed");

    assert_eq!(key, "C");
}

#[test]
fn the_key_of_an_a_minor_chord_is_am() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    // A3, C4, E4
    let track = chord_track(dir.path(), "a_minor.wav", &[57.0, 60.0, 64.0]);

    let key = analyse_file_key(&track).expect("the key analysis must succeed");

    assert_eq!(key, "Am");
}

#[test]
fn the_key_analysis_is_deterministic_in_two_consecutive_runs() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = chord_track(dir.path(), "deterministic.wav", &[57.0, 60.0, 64.0]);

    let first = analyse_file_key(&track).expect("the key analysis must succeed");
    let second = analyse_file_key(&track).expect("the key analysis must succeed");

    assert_eq!(first, second);
}

#[test]
fn a_missing_file_is_reported_as_an_io_error_by_the_key_analysis() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let missing = dir.path().join("does_not_exist.wav");

    assert!(matches!(analyse_file_key(&missing), Err(BridgeError::Io)));
}

#[test]
fn the_engine_method_returns_the_same_key_as_the_free_function() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = chord_track(dir.path(), "engine_key.wav", &[60.0, 64.0, 67.0]);

    let engine = Engine::new(EngineConfig::default()).expect("engine creation must succeed");
    let from_engine = engine
        .analyse_file_key(&track)
        .expect("the key analysis must succeed");
    let from_function = analyse_file_key(&track).expect("the key analysis must succeed");

    assert_eq!(from_engine, from_function);
    assert_eq!(from_engine, "C");
}
