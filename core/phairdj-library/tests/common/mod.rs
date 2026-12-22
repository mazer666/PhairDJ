// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Shared helpers for the integration tests of `phairdj-library`.
//!
//! The test data is generated: small WAV files are written into a
//! temporary directory, so no binary file ever lands in the repository.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use phairdj_library::Library;

/// Write a short mono WAV file with the given tone.
///
/// Every frequency produces different bytes, so two files with different
/// tones have different content hashes.
pub fn write_wav(path: &Path, frequency: f32) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).expect("create wav");
    let samples = 4_410;
    for index in 0..samples {
        let time = index as f32 / spec.sample_rate as f32;
        let value = (time * frequency * 2.0 * std::f32::consts::PI).sin() * 0.4 * i16::MAX as f32;
        writer.write_sample(value as i16).expect("write sample");
    }
    writer.finalize().expect("finalize wav");
}

/// A temporary directory that holds a WAV file with the given tone.
pub fn wav_file(directory: &Path, name: &str, frequency: f32) -> PathBuf {
    let path = directory.join(name);
    write_wav(&path, frequency);
    path
}

/// A fresh library in a temporary directory.
pub fn library() -> (tempfile::TempDir, Library) {
    let dir = tempfile::tempdir().expect("tempdir");
    let library = Library::open(dir.path().join("library.db")).expect("open library");
    (dir, library)
}
