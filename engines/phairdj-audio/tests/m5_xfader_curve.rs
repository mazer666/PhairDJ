// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! m5_xfader_curve.rs — Integration tests of the selectable crossfader curves
//! against the real native library (`libphairdj_audio`).
//!
//! The tests drive the public `phairdj_audio::Engine` API and therefore
//! exercise the whole path: Rust facade → `extern "C"` binding → C++ engine.
//! No mock and no stub is involved; the shared library is linked dynamically
//! by `build.rs`.
//!
//! The engine is created with the default configuration.  On a machine with
//! an audio device the output callback runs at the same time as the test and
//! consumes the deck; the test signal is a constant, so the expectations do
//! not depend on the playback position.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use phairdj_audio::{CrossfaderCurve, Engine, EngineConfig};

/// Sample rate of the engine and of the test signals.
const SAMPLE_RATE: u32 = 44_100;

/// Frames of the test signal (30 s at 44.1 kHz).
///
/// The offline render consumes the material of the deck faster than real
/// time, so a signal of a few seconds can run out in the middle of a
/// measurement.  A signal of half a minute outlasts every render of the
/// tests below.
const SIGNAL_FRAMES: u32 = 30 * SAMPLE_RATE;

/// Level of the test signal: 8192 / 32768 is exactly 0.25.
const LEVEL: i16 = 8_192;

/// Amplitude of the test signal.
const AMPLITUDE: f32 = 0.25;

/// Frames per rendered block.
const BLOCK_FRAMES: u32 = 1_024;

/// Tolerance of a measured level (absolute amplitude).
const TOLERANCE: f32 = 0.01;

/// The gain of the equal-power curve in the centre of the travel.
const HALF_POWER: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The deadline for the producer thread of the deck to deliver material.
const MATERIAL_DEADLINE: Duration = Duration::from_secs(2);

/// A level above the noise floor: a render that carries more than this
/// holds real material of a deck.
const SIGNAL_FLOOR: f32 = 1.0e-4;

/// The smallest level the measurements of these tests may produce.
///
/// The quietest case is the equal-power curve at the edge of the travel:
/// 0.25 * 0.233 = 0.058.  A measured level below this floor means that the
/// deck had no material, not that the curve is wrong.
const MIN_SIGNAL: f32 = 0.01;

/// Blocks that let the ramp of the crossfader settle (10 ms ramp time).
const SETTLE_BLOCKS: u32 = 6;

/// How often a measurement is repeated when the deck had no material.
const MEASURE_ATTEMPTS: u32 = 3;

/// The duration of a rendered block of 1024 frames at 44.1 kHz.
const BLOCK_DURATION: Duration = Duration::from_micros(23_219);

/// The factor by which the offline render may outrun the real time.
const RENDER_SPEED_FACTOR: u32 = 1;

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

/// The test signal in a temporary directory.
///
/// The file is written once and reused by the runs that follow.  Its name
/// carries the length of the signal, so a signal of another length never
/// reuses the file of an earlier one.
fn test_signal(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("phairdj_xfader_tests");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    let path = dir.join(name);
    if !path.exists() {
        write_dc_wav(&path, SIGNAL_FRAMES, LEVEL);
    }
    path
}

/// Convert a crossfader position in the -1 … +1 notation into 0.0 … 1.0.
fn to_position(xfader: f32) -> f32 {
    (xfader + 1.0) * 0.5
}

/// Peak level of a rendered block.
fn peak(block: &[f32]) -> f32 {
    block.iter().fold(0.0f32, |acc, s| acc.max(s.abs()))
}

/// Render one block and return its peak level.
///
/// The render is paced: a deck fills its ring buffer in a thread of its own,
/// and a render that outruns the refill drains the buffer.  The deck would
/// then go silent in the middle of a measurement, and the level of the
/// render would depend on the scheduling of the thread and not on the curve.
fn render_peak(engine: &Engine) -> f32 {
    let block = engine
        .render_block(BLOCK_FRAMES)
        .expect("render must succeed");
    std::thread::sleep(BLOCK_DURATION / RENDER_SPEED_FACTOR);
    peak(&block)
}

/// Wait until the deck delivers audio.
///
/// The producer thread of the deck decodes in a thread of its own, so the
/// material is not there the moment `play()` returns.  The helper polls the
/// render until the output carries a signal, so the comparison of the curves
/// never runs on an empty buffer.
///
/// The wait ends after `MATERIAL_DEADLINE`: a test that never sees material
/// fails with a clear message instead of comparing silence.
fn wait_for_signal(engine: &Engine) {
    let deadline = Instant::now() + MATERIAL_DEADLINE;
    while Instant::now() < deadline {
        if render_peak(engine) > SIGNAL_FLOOR {
            return;
        }
    }
    panic!("the deck did not deliver a signal within {MATERIAL_DEADLINE:?}");
}

/// The level the master output carries for a curve and a crossfader position.
///
/// The crossfader of the engine is ramped, so the ramps are allowed to settle
/// before the block is measured.  The deck holds a constant signal, so the
/// level is the gain of the crossfader times the amplitude of the signal.
///
/// The measurement waits for the material of the deck and repeats itself
/// when the deck had nothing to deliver: a render without material is a
/// fault of the timing, not a property of the curve.
fn measure_level(engine: &Engine, curve: CrossfaderCurve, xfader: f32) -> f32 {
    engine
        .set_crossfader_curve(curve)
        .expect("the curve must be accepted");
    engine.set_crossfader(to_position(xfader));

    for _ in 0..MEASURE_ATTEMPTS {
        // The deck is filled by a background thread.
        wait_for_signal(engine);

        // Let the ramp of the crossfader settle (10 ms ramp time).
        for _ in 0..SETTLE_BLOCKS {
            render_peak(engine);
        }

        let level = render_peak(engine);
        if level > MIN_SIGNAL {
            return level;
        }
    }

    panic!("the deck did not deliver material for the measurement");
}

// ---------------------------------------------------------------------------
// The API
// ---------------------------------------------------------------------------

#[test]
fn the_engine_starts_with_the_equal_power_curve() {
    let engine = engine();
    assert_eq!(engine.crossfader_curve(), CrossfaderCurve::ConstantPower);
    assert_eq!(CrossfaderCurve::default(), CrossfaderCurve::ConstantPower);
}

#[test]
fn every_curve_is_read_back() {
    let engine = engine();
    for curve in CrossfaderCurve::ALL {
        assert!(engine.set_crossfader_curve(curve).is_ok());
        assert_eq!(engine.crossfader_curve(), curve);
    }
}

// ---------------------------------------------------------------------------
// The sound of the curves
// ---------------------------------------------------------------------------

#[test]
fn the_three_curves_shape_the_output_differently() {
    let engine = engine();
    let path = test_signal("xfader_curve_30s.wav");
    engine
        .load(0, &path)
        .expect("the deck must load the signal");
    engine.play(0).expect("the deck must start");

    // The centre of the travel: the equal-power curve keeps the volume of one
    // deck, the linear curve halves it, the ScratchCut curve keeps both decks
    // at unity.
    let centre_constant_power = measure_level(&engine, CrossfaderCurve::ConstantPower, 0.0);
    let centre_linear = measure_level(&engine, CrossfaderCurve::Linear, 0.0);
    let centre_scratch_cut = measure_level(&engine, CrossfaderCurve::ScratchCut, 0.0);

    assert!(
        (centre_constant_power - centre_linear).abs() > TOLERANCE,
        "constant power {centre_constant_power} and linear {centre_linear} must differ"
    );
    assert!(
        (centre_scratch_cut - centre_linear).abs() > TOLERANCE,
        "scratch cut {centre_scratch_cut} and linear {centre_linear} must differ"
    );
    assert!(
        (centre_scratch_cut - centre_constant_power).abs() > TOLERANCE,
        "scratch cut {centre_scratch_cut} and constant power {centre_constant_power} must differ"
    );

    // The expected levels of the centre.
    assert!(
        (centre_constant_power - AMPLITUDE * HALF_POWER).abs() < TOLERANCE,
        "constant power at the centre was {centre_constant_power}"
    );
    assert!(
        (centre_linear - AMPLITUDE * 0.5).abs() < TOLERANCE,
        "linear at the centre was {centre_linear}"
    );
    assert!(
        (centre_scratch_cut - AMPLITUDE).abs() < TOLERANCE,
        "scratch cut at the centre was {centre_scratch_cut}"
    );
}

#[test]
fn the_curves_differ_at_the_edges_of_the_travel() {
    let engine = engine();
    let path = test_signal("xfader_curve_edges_30s.wav");
    engine
        .load(0, &path)
        .expect("the deck must load the signal");
    engine.play(0).expect("the deck must start");

    // The right edge of the travel: Deck A is cut away.
    let right_constant_power = measure_level(&engine, CrossfaderCurve::ConstantPower, 0.85);
    let right_linear = measure_level(&engine, CrossfaderCurve::Linear, 0.85);
    let right_scratch_cut = measure_level(&engine, CrossfaderCurve::ScratchCut, 0.85);

    assert!(
        (right_constant_power - right_linear).abs() > TOLERANCE,
        "constant power {right_constant_power} and linear {right_linear} must differ"
    );
    assert!(
        (right_scratch_cut - right_linear).abs() > TOLERANCE,
        "scratch cut {right_scratch_cut} and linear {right_linear} must differ"
    );
    assert!(
        (right_scratch_cut - right_constant_power).abs() > TOLERANCE,
        "scratch cut {right_scratch_cut} and constant power {right_constant_power} must differ"
    );

    // The ScratchCut curve cuts Deck A only in the outer region, so the deck
    // is still loud there; the other two curves have already faded it out.
    assert!(
        right_scratch_cut > right_constant_power,
        "scratch cut {right_scratch_cut} must be louder than constant power {right_constant_power}"
    );
    assert!(
        right_scratch_cut > right_linear,
        "scratch cut {right_scratch_cut} must be louder than linear {right_linear}"
    );

    // The left edge of the travel: Deck A is still at full level with the
    // equal-power and the ScratchCut curve, the linear curve fades it a
    // little.
    let left_constant_power = measure_level(&engine, CrossfaderCurve::ConstantPower, -0.85);
    let left_linear = measure_level(&engine, CrossfaderCurve::Linear, -0.85);
    let left_scratch_cut = measure_level(&engine, CrossfaderCurve::ScratchCut, -0.85);

    assert!(
        (left_constant_power - left_linear).abs() > TOLERANCE,
        "constant power {left_constant_power} and linear {left_linear} must differ"
    );
    assert!(
        (left_scratch_cut - left_linear).abs() > TOLERANCE,
        "scratch cut {left_scratch_cut} and linear {left_linear} must differ"
    );

    // The expected levels of the left edge.
    assert!(
        (left_constant_power - AMPLITUDE * 0.9931).abs() < TOLERANCE,
        "constant power at the left edge was {left_constant_power}"
    );
    assert!(
        (left_linear - AMPLITUDE * 0.925).abs() < TOLERANCE,
        "linear at the left edge was {left_linear}"
    );
    assert!(
        (left_scratch_cut - AMPLITUDE).abs() < TOLERANCE,
        "scratch cut at the left edge was {left_scratch_cut}"
    );
}

#[test]
fn the_curve_survives_a_change_of_the_crossfader_position() {
    let engine = engine();
    let path = test_signal("xfader_curve_switch_30s.wav");
    engine
        .load(0, &path)
        .expect("the deck must load the signal");
    engine.play(0).expect("the deck must start");

    engine
        .set_crossfader_curve(CrossfaderCurve::ScratchCut)
        .expect("the curve must be accepted");
    engine.set_crossfader(to_position(0.85));

    // The curve does not change when the crossfader travels.
    for position in [0.0, 0.5, 1.0] {
        engine.set_crossfader(position);
        render_peak(&engine);
        assert_eq!(engine.crossfader_curve(), CrossfaderCurve::ScratchCut);
    }
}
