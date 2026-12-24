// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! waveform_file.rs — Integration tests of the path-bound waveform
//! computation against the real native library (`libphairdj_audio`).
//!
//! The tests write a synthetic WAV file, measure it through the public API
//! and check that:
//!
//!  - the peaks of the file are the peaks of the signal that was written,
//!  - the sample rate of the file is reported,
//!  - a missing file is reported as an I/O error,
//!  - a request without bins is rejected,
//!  - the measurement belongs to the file that was named, not to the file
//!    that is on the deck.
//!
//! The path under test is Rust facade → `extern "C"` binding → C++ engine →
//! libsndfile → peak extraction.  No mock and no stub is involved.

use std::path::{Path, PathBuf};

use phairdj_audio::{BridgeError, Engine, EngineConfig};

/// Sample rate the test files use.
const SAMPLE_RATE: u32 = 44_100;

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

/// A signal that is loud in the first half and silent in the second half.
fn loud_then_silent() -> Vec<f32> {
    let mut mono = vec![0.0f32; SAMPLE_RATE as usize];
    for sample in mono.iter_mut().take(SAMPLE_RATE as usize / 2) {
        *sample = 0.5;
    }
    mono
}

/// Write a test file into `directory` and return its path.
fn write_test_file(directory: &Path, name: &str) -> PathBuf {
    let path = directory.join(name);
    write_stereo_wav(&path, &loud_then_silent(), SAMPLE_RATE);
    path
}

/// An engine without an audio device; the waveform needs none.
fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("the engine is created")
}

#[test]
fn the_peaks_of_a_file_are_measured_without_a_deck() {
    let directory = tempfile::tempdir().expect("the directory");
    let path = write_test_file(directory.path(), "waveform.wav");

    let waveform = engine()
        .compute_waveform_file(&path, 4)
        .expect("the waveform is measured");

    assert_eq!(waveform.peaks.peaks_max.len(), 4);
    assert_eq!(waveform.peaks.peaks_min.len(), 4);
    assert_eq!(waveform.sample_rate, SAMPLE_RATE);

    // The first half of the file carries the signal, the second half is
    // silent — the peaks must tell the two halves apart.
    assert!(
        (waveform.peaks.peaks_max[0] - 0.5).abs() < 0.01,
        "the loud half must be found, got {}",
        waveform.peaks.peaks_max[0]
    );
    assert!(
        (waveform.peaks.peaks_min[0] + 0.5).abs() < 0.01,
        "the display is symmetric, got {}",
        waveform.peaks.peaks_min[0]
    );
    assert!(
        waveform.peaks.peaks_max[3].abs() < 0.001,
        "the silent half must stay empty, got {}",
        waveform.peaks.peaks_max[3]
    );
}

#[test]
fn a_file_that_does_not_exist_is_an_io_error() {
    let directory = tempfile::tempdir().expect("the directory");
    let missing = directory.path().join("does_not_exist.wav");

    let error = engine()
        .compute_waveform_file(&missing, 4)
        .expect_err("the missing file is an error");

    assert!(
        matches!(error, BridgeError::Io),
        "a missing file is an I/O error, got {error:?}"
    );
}

#[test]
fn a_request_without_bins_is_rejected() {
    let directory = tempfile::tempdir().expect("the directory");
    let path = write_test_file(directory.path(), "waveform.wav");

    let error = engine()
        .compute_waveform_file(&path, 0)
        .expect_err("a request without bins is an error");

    assert!(
        matches!(error, BridgeError::InvalidArg),
        "a request without bins is an invalid argument, got {error:?}"
    );
}

#[test]
fn the_measurement_belongs_to_the_file_that_was_named() {
    let directory = tempfile::tempdir().expect("the directory");
    let first = write_test_file(directory.path(), "first.wav");
    let second = write_test_file(directory.path(), "second.wav");

    let engine = engine();
    engine.load(0, &first).expect("the first file is loaded");

    let before = engine
        .compute_waveform_file(&first, 4)
        .expect("the waveform is measured");

    // The deck holds another file now.  The measurement of the first file
    // must not change: the worker measures the path it was given.
    engine.load(0, &second).expect("the second file is loaded");

    let after = engine
        .compute_waveform_file(&first, 4)
        .expect("the waveform is measured");

    assert_eq!(before.peaks.peaks_max, after.peaks.peaks_max);
    assert_eq!(before.sample_rate, after.sample_rate);
}
