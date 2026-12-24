// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! m5_loudness.rs — Integration tests of the loudness analysis against the
//! real native library (`libphairdj_audio`).
//!
//! The tests write sine waves to WAV files, analyse them through the public
//! API and check that:
//!
//!  - a sine at -6 dBFS and a sine at -18 dBFS differ by 12 LU,
//!  - silence yields finite values (no NaN, no infinity),
//!  - the measured peak matches the amplitude of the sine.
//!
//! The path under test is Rust facade → `extern "C"` binding → C++ engine →
//! libsndfile → BS.1770-4 meter.  No mock and no stub is involved.

use std::path::Path;

use phairdj_audio::{analyse_file, recommended_trim_linear};

/// Write a 16-bit PCM stereo WAV file with a sine wave.
///
/// `amplitude` is the peak amplitude of the sine; 0.5 is a sine at
/// -6 dBFS.
fn write_sine_wav(path: &Path, amplitude: f32, seconds: f32, sample_rate: u32) {
    let frames = (seconds * sample_rate as f32) as usize;
    let mut data = Vec::with_capacity(frames * 4);
    for index in 0..frames {
        let phase = 2.0 * std::f64::consts::PI * 1000.0 * index as f64 / f64::from(sample_rate);
        let value = (amplitude as f64 * phase.sin()).clamp(-1.0, 1.0);
        let sample = (value * 32767.0).round() as i16;
        data.extend_from_slice(&sample.to_le_bytes());
        data.extend_from_slice(&sample.to_le_bytes());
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

/// A sine wave of the given peak amplitude in a temporary directory.
fn sine_track(dir: &Path, name: &str, amplitude: f32) -> std::path::PathBuf {
    let path = dir.join(name);
    write_sine_wav(&path, amplitude, 2.0, 44_100);
    path
}

#[test]
fn the_analysis_reports_the_loudness_of_a_track() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = sine_track(dir.path(), "loud.wav", 0.5);

    let analysis = analyse_file(&track).expect("the analysis must succeed");

    let lufs = analysis
        .integrated_lufs
        .expect("the analysis must report a loudness");
    assert!(lufs.is_finite(), "the loudness must be finite: {lufs}");
    // A sine at -6 dBFS in two channels measures about -6 LUFS: the mean
    // square of the sine is half of the square of its amplitude, the two
    // channels add up and the K-weighting adds 0.67 dB at 1 kHz.
    assert!(
        (lufs - (-6.0)).abs() < 0.6,
        "the measured loudness {lufs} must be near -6 LUFS"
    );
}

#[test]
fn twelve_decibels_of_level_are_twelve_lu() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let loud = sine_track(dir.path(), "loud.wav", 0.5);
    let quiet = sine_track(dir.path(), "quiet.wav", 0.125);

    let loud_lufs = analyse_file(&loud)
        .expect("the analysis must succeed")
        .integrated_lufs
        .expect("a loudness");
    let quiet_lufs = analyse_file(&quiet)
        .expect("the analysis must succeed")
        .integrated_lufs
        .expect("a loudness");

    let difference = loud_lufs - quiet_lufs;
    assert!(
        (difference - 12.0).abs() < 0.2,
        "the difference {difference} must be 12 LU"
    );
}

#[test]
fn the_analysis_reports_the_peak_of_a_track() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = sine_track(dir.path(), "peak.wav", 0.5);

    let analysis = analyse_file(&track).expect("the analysis must succeed");

    let peak = analysis.peak_dbfs.expect("a peak");
    assert!(peak.is_finite(), "the peak must be finite: {peak}");
    assert!(
        (peak - (-6.0)).abs() < 0.3,
        "the measured peak {peak} must be near -6 dBFS"
    );
}

#[test]
fn silence_does_not_produce_nan_or_infinity() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = sine_track(dir.path(), "silence.wav", 0.0);

    let analysis = analyse_file(&track).expect("the analysis must succeed");

    let lufs = analysis.integrated_lufs.expect("a loudness");
    let peak = analysis.peak_dbfs.expect("a peak");
    let true_peak = analysis.true_peak_dbfs.expect("a true peak");
    assert!(lufs.is_finite(), "the loudness must be finite: {lufs}");
    assert!(peak.is_finite(), "the peak must be finite: {peak}");
    assert!(
        true_peak.is_finite(),
        "the true peak must be finite: {true_peak}"
    );
}

#[test]
fn the_auto_gain_leaves_the_headroom_of_a_loud_track() {
    let dir = tempfile::tempdir().expect("a temporary directory must be creatable");
    let track = sine_track(dir.path(), "hot.wav", 0.5);

    let analysis = analyse_file(&track).expect("the analysis must succeed");
    let lufs = analysis.integrated_lufs.expect("a loudness");
    let peak = analysis.true_peak_dbfs.expect("a true peak");

    let gain = recommended_trim_linear(lufs, peak, -14.0);

    assert!(
        (0.25..=2.0).contains(&gain),
        "the gain {gain} must stay inside the trim range"
    );
    assert!(
        peak + 20.0 * gain.log10() <= -1.0 + 0.01,
        "the peak must stay below the ceiling"
    );
}
