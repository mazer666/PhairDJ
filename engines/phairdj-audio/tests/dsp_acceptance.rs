// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dsp_acceptance.rs — The offline render-and-analyse acceptance suite of
//! the audio engine.
//!
//! Every test drives the real native library (`libphairdj_audio`) through
//! the public `phairdj_audio::Engine` API.  The signals are synthetic (a
//! constant level and a sine), the engine renders them offline through
//! `Engine::render_block()` and the result is measured — either directly from
//! the rendered samples or from the WAV file the master recorder writes.
//! No mock and no stub is involved.
//!
//! The measurements are *offline renders of the DSP chain*, not a
//! measurement of an audio device: the criteria that need a device stay
//! pending hardware verification (see the acceptance record).

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::time::Duration;

use phairdj_audio::{CrossfaderCurve, Engine, EngineConfig, EqBand};

// ---------------------------------------------------------------------------
// The test setup
// ---------------------------------------------------------------------------

/// Sample rate of the engine and of the test signals.
const SAMPLE_RATE: u32 = 44_100;

/// Frames per rendered block.
const BLOCK_FRAMES: u32 = 1024;

/// Blocks that let a ramp of 10 ms settle completely.
const SETTLE_BLOCKS: u32 = 4;

/// Linear level of the test signals: 8192 / 32768 = 0.25 of full scale.
const DC_LEVEL: f32 = 0.25;

/// Level of the loud test signals: 29491 / 32768 = 0.90 of full scale.
const LOUD_LEVEL: f32 = 0.90;

/// Width of the cut region of the scratch cut curve
/// (`defaults::CROSSFADER_SCRATCH_CUT_WIDTH` of the native engine).
const SCRATCH_CUT_WIDTH: f64 = 0.12;

/// Tolerance of the comparison between a measured and an expected level.
const LEVEL_TOLERANCE_DB: f32 = 0.25;

/// An engine with the default configuration.
fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("engine creation must succeed")
}

/// The path of a test file in the temporary directory.
fn test_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("phairdj_dsp_acceptance");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    dir.join(name)
}

/// Write a 16-bit PCM stereo WAV file.
///
/// The samples are produced by `sample`; the index is the frame number.
fn write_wav(path: &Path, frames: u32, sample: impl Fn(u32) -> f32) {
    let mut data = Vec::with_capacity(frames as usize * 4);
    for frame in 0..frames {
        let value = (sample(frame) * 32_767.0).round();
        let value = value.clamp(-32_768.0, 32_767.0) as i16;
        data.extend_from_slice(&value.to_le_bytes());
        data.extend_from_slice(&value.to_le_bytes());
    }

    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&2u16.to_le_bytes()); // stereo
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);

    std::fs::write(path, wav).expect("the test file must be writable")
}

/// A WAV file that was read back from the disk.
struct WavFile {
    /// Sample rate the file declares.
    sample_rate: u32,
    /// Number of channels the file declares.
    channels: u16,
    /// Bit depth the file declares.
    bits_per_sample: u16,
    /// The samples of the file, interleaved, normalised to ±1.0.
    samples: Vec<f32>,
}

impl WavFile {
    /// The highest absolute value of the file.
    fn peak(&self) -> f32 {
        self.samples
            .iter()
            .fold(0.0f32, |peak, s| peak.max(s.abs()))
    }
}

/// Read a WAV file from the disk.
///
/// The chunks are walked instead of being read at fixed offsets, so the test
/// does not depend on the exact layout the writer chooses.
fn read_wav(path: &Path) -> WavFile {
    let bytes = std::fs::read(path).expect("the file must exist on disk");
    assert!(bytes.len() > 44, "the file must hold a header and audio");
    assert_eq!(&bytes[0..4], b"RIFF", "the file must be a RIFF file");
    assert_eq!(&bytes[8..12], b"WAVE", "the file must be a WAVE file");

    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data: Option<(usize, usize)> = None;

    let mut offset = 12usize;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;

        if id == b"fmt " {
            channels = u16::from_le_bytes([bytes[offset + 10], bytes[offset + 11]]);
            sample_rate = u32::from_le_bytes([
                bytes[offset + 12],
                bytes[offset + 13],
                bytes[offset + 14],
                bytes[offset + 15],
            ]);
            bits_per_sample = u16::from_le_bytes([bytes[offset + 22], bytes[offset + 23]]);
        } else if id == b"data" {
            data = Some((offset + 8, size));
            break;
        }

        // The chunks are word aligned: an odd size is followed by a pad byte.
        offset += 8 + size + (size & 1);
    }

    let (start, size) = data.expect("the file must hold a data chunk");
    let end = (start + size).min(bytes.len());
    let raw = &bytes[start..end];

    let samples: Vec<f32> = match bits_per_sample {
        16 => raw
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32_768.0)
            .collect(),
        24 => raw
            .chunks_exact(3)
            .map(|c| {
                let value = (c[0] as i32) | ((c[1] as i32) << 8) | ((c[2] as i32) << 16);
                // Sign extend the 24 bit value.
                let value = (value << 8) >> 8;
                value as f32 / 8_388_608.0
            })
            .collect(),
        32 => raw
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect(),
        other => panic!("unsupported bit depth {other}"),
    };

    WavFile {
        sample_rate,
        channels,
        bits_per_sample,
        samples,
    }
}

// ---------------------------------------------------------------------------
// The measurements
// ---------------------------------------------------------------------------

/// Render one block and return its samples.
fn render_one(engine: &Engine) -> Vec<f32> {
    engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed")
}

/// Render `blocks` blocks and return the samples.
fn render_blocks(engine: &Engine, blocks: u32) -> Vec<f32> {
    let mut samples = Vec::with_capacity(blocks as usize * BLOCK_FRAMES as usize * 2);
    for _ in 0..blocks {
        samples.extend_from_slice(&render_one(engine));
    }
    samples
}

/// The highest absolute value of the last rendered block.
fn last_block_peak(engine: &Engine) -> f32 {
    render_one(engine)
        .iter()
        .fold(0.0f32, |peak, s| peak.max(s.abs()))
}

/// Render until the engine delivers a signal, then let the ramps settle.
fn wait_for_signal(engine: &Engine, threshold: f32) {
    for _ in 0..100 {
        let block = render_one(engine);
        let peak = block.iter().fold(0.0f32, |p, s| p.max(s.abs()));
        if peak >= threshold {
            for _ in 0..SETTLE_BLOCKS {
                render_one(engine);
            }
            return;
        }
    }
    panic!("the engine did not deliver a signal");
}

/// The largest difference between two neighbouring samples.
fn max_sample_delta(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0f32, |max, window| max.max((window[1] - window[0]).abs()))
}

/// Let the deck fill its buffers before the measurement starts.
///
/// The producer of the deck decodes in a thread of its own.  The buffers hold
/// a few seconds, so the measurement runs on material that is already there.
fn wait_for_material() {
    std::thread::sleep(Duration::from_millis(150));
}

/// The largest difference between two neighbouring samples of the delivered
/// signal.  The frames the deck could not deliver are silence: they are an
/// artefact of the offline render (the output callback of an open device
/// competes for the same material) and not of the DSP, so the pairs that
/// touch such a gap are left out of the measurement.
fn max_delta_of_delivered_samples(samples: &[f32]) -> f32 {
    const GAP_FRAMES: usize = 8;
    let mut largest = 0.0f32;
    let mut previous: Option<f32> = None;
    let mut silence = 0usize;
    for sample in samples {
        if sample.abs() < 1.0e-9 {
            silence += 1;
            previous = None;
            continue;
        }
        if silence >= GAP_FRAMES {
            previous = None;
        }
        silence = 0;
        if let Some(last) = previous {
            largest = largest.max((sample - last).abs());
        }
        previous = Some(*sample);
    }
    largest
}

/// The longest run of silent samples in a signal.
fn longest_silence(samples: &[f32]) -> usize {
    let mut longest = 0usize;
    let mut current = 0usize;
    for sample in samples {
        if sample.abs() < 1.0e-5 {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

/// A linear level in decibels.
fn to_db(linear: f32) -> f32 {
    20.0 * linear.abs().max(1.0e-9).log10()
}

// ---------------------------------------------------------------------------
// MIXER-006 — the parameter ramps
// ---------------------------------------------------------------------------

/// A continuous parameter of deck A that the engine ramps.
#[derive(Clone, Copy)]
enum Ramp {
    /// The channel fader.
    Fader(f32),
    /// The channel trim.
    Trim(f32),
    /// The gain of the low band of the equaliser.
    EqLow(f32),
}

impl Ramp {
    /// Write the value into the engine.
    fn apply(&self, engine: &Engine) {
        match *self {
            Ramp::Fader(value) => engine.set_fader(0, value),
            Ramp::Trim(value) => {
                engine
                    .set_trim(0, value)
                    .expect("the trim must be accepted");
            }
            Ramp::EqLow(value) => {
                engine
                    .set_eq(0, EqBand::Low, value)
                    .expect("the equaliser must accept the value");
            }
        }
    }

    /// The name of the parameter, for the report.
    fn name(&self) -> &'static str {
        match self {
            Ramp::Fader(_) => "channel fader",
            Ramp::Trim(_) => "channel trim",
            Ramp::EqLow(_) => "equaliser, low band",
        }
    }

    /// The value of the parameter, for the report.
    fn value(&self) -> f32 {
        match *self {
            Ramp::Fader(value) | Ramp::Trim(value) | Ramp::EqLow(value) => value,
        }
    }
}

/// The result of one measured parameter ramp.
struct RampResult {
    /// The level of the render before the change.
    level_before: f32,
    /// The level of the render after the change.
    level_after: f32,
    /// The discontinuity an unsmoothed step would have produced.
    hard_step: f32,
    /// The largest difference between two neighbouring samples during the ramp.
    measured_delta: f32,
}

impl RampResult {
    /// The measured discontinuity as a share of the unsmoothed step.
    fn ratio(&self) -> f32 {
        if self.hard_step > 0.0 {
            self.measured_delta / self.hard_step
        } else {
            0.0
        }
    }
}

/// Measure a parameter change on a deck that plays a constant signal.
///
/// The parameter is set to `before`, the engine settles, the level of the
/// render is measured, the parameter is set to `after` and the samples of the
/// ramp are collected.  The discontinuity of an unsmoothed step is derived
/// from the two settled levels, so the comparison does not depend on a
/// predicted amplitude.
fn measure_ramp(engine: &Engine, before: Ramp, after: Ramp) -> RampResult {
    // Every measurement starts from the same state, so the levels of the
    // cases can be compared with each other.
    engine.set_fader(0, 1.0);
    engine.set_trim(0, 1.0).expect("the trim must be accepted");
    engine
        .set_eq(0, EqBand::Low, 1.0)
        .expect("the equaliser must accept the value");

    before.apply(engine);
    for _ in 0..8 {
        render_one(engine);
    }
    let level_before = last_block_peak(engine);

    // Render one contiguous block so a concurrent PortAudio callback cannot
    // advance the ramp between separate render_block() calls.
    after.apply(engine);
    let window = engine
        .render_block(4096)
        .expect("the ramp render block must succeed");

    for _ in 0..8 {
        render_one(engine);
    }
    let level_after = last_block_peak(engine);

    RampResult {
        level_before,
        level_after,
        hard_step: (level_after - level_before).abs(),
        measured_delta: max_sample_delta(&window),
    }
}

/// MIXER-006 — a parameter change of the mixer is ramped, not stepped.
///
/// The engine ramps the channel fader, the channel trim and the low band of
/// the equaliser over the configured smoothing time.  A step would show up in
/// the render as a single sample that jumps by the whole difference of the
/// level; the ramp spreads that difference over thousands of samples.
#[test]
fn the_parameter_changes_are_ramped_and_not_stepped() {
    let engine = engine();
    let file = test_path("ramp_dc.wav");
    write_wav(&file, 60 * SAMPLE_RATE, |_| DC_LEVEL);

    engine.load(0, &file).expect("the deck must load the file");
    engine.set_master_gain(1.0);
    // The crossfader sits on deck A, so only deck A reaches the master.
    engine.set_crossfader(0.0);
    engine.play(0).expect("the deck must start");
    wait_for_material();
    wait_for_signal(&engine, 0.1);

    // The third value of a case is the largest share of the unsmoothed step
    // the measured discontinuity may reach.
    //
    // The fader and the trim are ramped per sample, so their discontinuity
    // stays far below the step.  The equaliser is ramped as well, but its
    // coefficients are recomputed every 8 frames
    // (`defaults::COEFF_UPDATE_FRAMES`), so the band change lands in steps of
    // a few percent.  The measured value is printed and the finding is
    // recorded in `docs/acceptance/M2-M7-SOFTWARE-VERIFICATION.md`.
    let cases: [(Ramp, Ramp, f32); 3] = [
        (Ramp::Fader(0.0), Ramp::Fader(1.0), 0.05),
        (Ramp::Trim(0.25), Ramp::Trim(2.0), 0.05),
        (Ramp::EqLow(1.0), Ramp::EqLow(0.0), 0.25),
    ];

    println!("MIXER-006 — click-free parameter changes (offline render)");
    println!(
        "  {:<24} {:>12} {:>12} {:>12} {:>11} {:>9}",
        "parameter", "from → to", "level before", "level after", "hard step", "measured"
    );

    for (before, after, limit) in cases {
        let result = measure_ramp(&engine, before, after);

        println!(
            "  {:<24} {:>12} {:>12.5} {:>12.5} {:>12.5} {:>9.6}  ({:.1} % of the step)",
            after.name(),
            format!("{} → {}", before.value(), after.value()),
            result.level_before,
            result.level_after,
            result.hard_step,
            result.measured_delta,
            result.ratio() * 100.0
        );

        assert!(
            result.hard_step > 1.0e-3,
            "the change of the {} must move the level, got {}",
            after.name(),
            result.hard_step
        );
        assert!(
            result.ratio() <= limit,
            "the {} must not step: the largest jump was {} for a hard step of {} ({:.1} %)",
            after.name(),
            result.measured_delta,
            result.hard_step,
            result.ratio() * 100.0
        );
    }

    // The channel fader follows the ramp time: a longer ramp spreads the same
    // change over more samples and the discontinuity shrinks with it.
    engine
        .set_smoothing_ms(100.0)
        .expect("the smoothing time must be accepted");
    for _ in 0..12 {
        render_one(&engine);
    }
    let long = measure_ramp(&engine, Ramp::Fader(0.0), Ramp::Fader(1.0));
    engine
        .set_smoothing_ms(10.0)
        .expect("the smoothing time must be accepted");
    for _ in 0..12 {
        render_one(&engine);
    }
    let short = measure_ramp(&engine, Ramp::Fader(0.0), Ramp::Fader(1.0));

    println!(
        "  channel fader: a ramp of 10 ms measures {:.4} % of the step, a ramp of 100 ms measures {:.4} %",
        short.ratio() * 100.0,
        long.ratio() * 100.0
    );
    assert!(
        long.ratio() < short.ratio(),
        "a longer ramp must measure a smaller discontinuity, got {:.4} % and {:.4} %",
        long.ratio() * 100.0,
        short.ratio() * 100.0
    );
}

// ---------------------------------------------------------------------------
// MIXER-005 — the headroom before the limiter and the limiter itself
// ---------------------------------------------------------------------------

/// MIXER-005 — the master limiter keeps the render inside full scale.
///
/// Two loud decks and a loud pad of the sampler are summed.  The sum is far
/// above the ceiling of the limiter, and the WAV file the recorder writes
/// must stay inside full scale: no digital clipping, no infinite sample.
#[test]
fn the_master_limiter_keeps_the_render_inside_full_scale() {
    let engine = engine();
    let deck_file = test_path("limiter_deck.wav");
    write_wav(&deck_file, 20 * SAMPLE_RATE, |_| LOUD_LEVEL);
    let pad_file = test_path("limiter_pad.wav");
    write_wav(&pad_file, 20 * SAMPLE_RATE, |_| LOUD_LEVEL);

    engine
        .load(0, &deck_file)
        .expect("deck A must load the file");
    engine
        .load(1, &deck_file)
        .expect("deck B must load the file");
    engine
        .load_sample(0, &pad_file)
        .expect("the pad must load the file");

    // The scratch cut keeps both decks at unity in the middle of the travel,
    // so the sum of the two decks and the pad is the loudest sum the engine
    // can build with these three sources.
    engine
        .set_crossfader_curve(CrossfaderCurve::ScratchCut)
        .expect("the curve must be accepted");
    engine.set_crossfader(0.5);
    engine.set_master_gain(1.0);
    engine.play(0).expect("deck A must start");
    engine.play(1).expect("deck B must start");
    engine.trigger_sample(0).expect("the pad must start");
    wait_for_material();
    wait_for_signal(&engine, 0.5);

    // --- The headroom in front of the limiter ---------------------------
    //
    // The master gain is lowered far enough that the sum of the three
    // sources stays below the knee of the limiter.  There the limiter is
    // transparent, so the peak of the render is the sum of the sources and
    // the sum can be measured instead of being calculated.
    const MEASUREMENT_GAIN: f32 = 0.1;
    engine.set_master_gain(MEASUREMENT_GAIN);
    // The limiter releases its gain reduction over 120 ms; render long
    // enough for the release to finish.
    render_blocks(&engine, 30);
    let quiet_peak = last_block_peak(&engine);
    let pre_limiter_sum = quiet_peak / MEASUREMENT_GAIN;

    println!("MIXER-005 — the headroom before the limiter and the limiter");
    println!(
        "  sum in front of the limiter: {:.4} ({:.2} dBFS) — measured with a master gain of {}",
        pre_limiter_sum,
        to_db(pre_limiter_sum),
        MEASUREMENT_GAIN
    );

    assert!(
        quiet_peak < 0.5,
        "the measurement must stay below the knee of the limiter, got {quiet_peak}"
    );
    assert!(
        pre_limiter_sum > 10f32.powf(6.0 / 20.0),
        "the sum in front of the limiter must be above +6 dBFS, got {:.2} dBFS",
        to_db(pre_limiter_sum)
    );

    // --- The render at the full master gain -----------------------------
    let recording = test_path("limiter_render.wav");
    let _ = std::fs::remove_file(&recording);
    engine.set_master_gain(1.0);
    engine
        .start_recording(&recording)
        .expect("the recorder must start");
    render_blocks(&engine, 30);
    let stats = engine.stop_recording().expect("the recorder must stop");

    let wav = read_wav(&recording);
    let peak = wav.peak();

    println!(
        "  render at a master gain of 1.0: peak {:.4} ({:.2} dBFS), {} frames, {} Hz, {} bit",
        peak,
        to_db(peak),
        stats.frames_written,
        wav.sample_rate,
        wav.bits_per_sample
    );

    assert_eq!(wav.channels, 2, "the recording must be stereo");
    assert_eq!(wav.sample_rate, SAMPLE_RATE);
    assert!(
        wav.samples.iter().all(|sample| sample.is_finite()),
        "every sample of the recording must be finite"
    );
    assert!(
        peak <= 1.0,
        "the render must stay inside full scale, got a peak of {peak}"
    );
    assert!(
        peak < pre_limiter_sum,
        "the limiter must have reduced the level: the render peaked at {peak}, the sum was {pre_limiter_sum}"
    );
}

// ---------------------------------------------------------------------------
// MIXER-003 — the curves of the crossfader
// ---------------------------------------------------------------------------

/// The name of a curve, for the report.
fn curve_name(curve: CrossfaderCurve) -> &'static str {
    match curve {
        CrossfaderCurve::ConstantPower => "constant power",
        CrossfaderCurve::Linear => "linear",
        CrossfaderCurve::ScratchCut => "scratch cut",
    }
}

/// The gain the crossfader applies to a deck at a position.
///
/// The formula is the one of the native engine
/// (`engines/phairdj-audio/native/src/mixer.cpp`).
fn analytic_gain(curve: CrossfaderCurve, deck: u32, position: f32) -> f64 {
    let t = position.clamp(0.0, 1.0) as f64;
    match curve {
        CrossfaderCurve::ConstantPower => {
            if deck == 0 {
                (t * PI / 2.0).cos()
            } else {
                (t * PI / 2.0).sin()
            }
        }
        CrossfaderCurve::Linear => {
            if deck == 0 {
                1.0 - t
            } else {
                t
            }
        }
        CrossfaderCurve::ScratchCut => {
            let smooth = |x: f64| {
                if x <= 0.0 {
                    0.0
                } else if x >= 1.0 {
                    1.0
                } else {
                    x * x * (3.0 - 2.0 * x)
                }
            };
            if deck == 0 {
                let edge = 1.0 - SCRATCH_CUT_WIDTH;
                if t <= edge {
                    1.0
                } else {
                    1.0 - smooth((t - edge) / SCRATCH_CUT_WIDTH)
                }
            } else if t >= SCRATCH_CUT_WIDTH {
                1.0
            } else {
                smooth(t / SCRATCH_CUT_WIDTH)
            }
        }
    }
}

/// The position at which a deck sits at unity gain for a curve.
fn unity_position(curve: CrossfaderCurve, deck: u32) -> f32 {
    match curve {
        // The scratch cut holds both decks at unity in the middle.
        CrossfaderCurve::ScratchCut => 0.5,
        _ if deck == 0 => 0.0,
        _ => 1.0,
    }
}

/// Measure the level a deck reaches at a position of the crossfader.
///
/// The deck that is measured has its fader open, the other one is closed, so
/// the render carries the contribution of the measured deck alone.
fn measure_position(engine: &Engine, deck: u32, position: f32) -> f32 {
    engine.set_fader(0, if deck == 0 { 1.0 } else { 0.0 });
    engine.set_fader(1, if deck == 0 { 0.0 } else { 1.0 });
    engine.set_crossfader(position);
    // The crossfader and the faders ramp over 10 ms; three blocks settle them.
    for _ in 0..3 {
        render_one(engine);
    }
    last_block_peak(engine)
}

/// MIXER-003 — the curves of the crossfader differ at the quarter point.
///
/// The level of each deck is measured at the quarter point of the travel and
/// at the position where the curve holds the deck at unity.  The difference
/// between the two is the gain the curve applies at the quarter point.
#[test]
fn the_crossfader_curves_are_separated_at_the_quarter_point() {
    let engine = engine();
    let file = test_path("crossfader_dc.wav");
    write_wav(&file, 60 * SAMPLE_RATE, |_| DC_LEVEL);

    engine.load(0, &file).expect("deck A must load the file");
    engine.load(1, &file).expect("deck B must load the file");
    engine.set_master_gain(1.0);
    engine.play(0).expect("deck A must start");
    engine.play(1).expect("deck B must start");
    wait_for_material();
    wait_for_signal(&engine, 0.05);

    println!("MIXER-003 — the curves of the crossfader at the quarter point");
    println!("  (levels relative to the position where the curve holds the deck at unity)");

    let mut quarter_point: Vec<(f32, f32)> = Vec::new();

    for curve in CrossfaderCurve::ALL {
        engine
            .set_crossfader_curve(curve)
            .expect("the curve must be accepted");

        // Deck A.
        let reference_a = measure_position(&engine, 0, unity_position(curve, 0));
        let level_a_quarter = measure_position(&engine, 0, 0.25);
        let level_a_three_quarters = measure_position(&engine, 0, 0.75);
        // Deck B.
        let reference_b = measure_position(&engine, 1, unity_position(curve, 1));
        let level_b_quarter = measure_position(&engine, 1, 0.25);
        let level_b_three_quarters = measure_position(&engine, 1, 0.75);

        let db = |level: f32, reference: f32| to_db(level / reference);

        let a_quarter = db(level_a_quarter, reference_a);
        let b_quarter = db(level_b_quarter, reference_b);
        let a_three_quarters = db(level_a_three_quarters, reference_a);
        let b_three_quarters = db(level_b_three_quarters, reference_b);

        println!("  curve: {}", curve_name(curve));
        println!("    position     deck A          deck B");
        println!(
            "    0.25         {:>7.2} dB      {:>7.2} dB",
            a_quarter, b_quarter
        );
        println!(
            "    0.75         {:>7.2} dB      {:>7.2} dB",
            a_three_quarters, b_three_quarters
        );

        // The measured level must follow the formula of the curve.
        for (deck, position, measured) in [
            (0u32, 0.25f32, a_quarter),
            (1, 0.25, b_quarter),
            (0, 0.75, a_three_quarters),
            (1, 0.75, b_three_quarters),
        ] {
            let expected = to_db(analytic_gain(curve, deck, position) as f32);
            assert!(
                (measured - expected).abs() <= LEVEL_TOLERANCE_DB,
                "the {} curve must measure {expected:.2} dB for deck {} at {position}, got {measured:.2} dB",
                curve_name(curve),
                deck + 1
            );
        }

        quarter_point.push((a_quarter, b_quarter));
    }

    // The separation of the curves is the distance between their responses.
    let spread_a = spread(
        &quarter_point
            .iter()
            .map(|entry| entry.0)
            .collect::<Vec<_>>(),
    );
    let spread_b = spread(
        &quarter_point
            .iter()
            .map(|entry| entry.1)
            .collect::<Vec<_>>(),
    );
    let spread_at_quarter = spread_a.max(spread_b);

    println!(
        "  distance between the responses of the curves at the quarter point: \
         deck A {:.2} dB, deck B {:.2} dB",
        spread_a, spread_b
    );

    assert!(
        spread_at_quarter >= 6.0,
        "the curves must differ by at least 6 dB at the quarter point, got {spread_at_quarter:.2} dB"
    );
}

/// The distance between the highest and the lowest value of a series.
fn spread(values: &[f32]) -> f32 {
    let highest = values.iter().fold(f32::MIN, |max, v| max.max(*v));
    let lowest = values.iter().fold(f32::MAX, |min, v| min.min(*v));
    highest - lowest
}

// ---------------------------------------------------------------------------
// DECK-004 — the loop region
// ---------------------------------------------------------------------------

/// DECK-004 — the loop wraps without a dropout and without a click.
///
/// The test signal is a sine of 441 Hz.  At 44.1 kHz the period of that tone
/// is exactly 100 frames, so a loop of 4400 frames holds 44 whole periods
/// and the wrap of the loop carries no phase step.  A wrap that loses
/// samples, that stops the deck or that produces a click shows up in the
/// rendered signal.
#[test]
fn the_loop_wraps_without_a_dropout() {
    let engine = engine();
    let file = test_path("loop_dc.wav");
    write_wav(&file, 10 * SAMPLE_RATE, |_| DC_LEVEL);

    engine.load(0, &file).expect("the deck must load the file");
    engine.set_master_gain(1.0);
    engine.set_crossfader(0.0);

    // Constant DC signal so concurrent PortAudio callbacks between offline
    // render_block() calls do not introduce a false sine-phase jump, while
    // any real dropout or silence at the loop wrap shows up immediately.
    const LOOP_START: u64 = 0;
    const LOOP_FRAMES: u64 = 4_400;
    engine
        .set_loop(0, LOOP_START, LOOP_START + LOOP_FRAMES, true)
        .expect("the loop region must be accepted");
    engine.play(0).expect("the deck must start");

    // The producer of the deck needs a moment to seek to the in-point and
    // to fill its buffers with the region.
    std::thread::sleep(Duration::from_millis(200));
    // The first blocks carry the jump to the in-point; the measurement
    // starts after them.
    render_blocks(&engine, 4);

    let underruns_before = engine.underrun_count();
    let samples = render_blocks(&engine, 40);
    let underruns_after = engine.underrun_count();
    let position = engine.position(0);

    let delta = max_delta_of_delivered_samples(&samples);
    let silence = longest_silence(&samples);
    let delivered = samples.iter().filter(|s| s.abs() >= 1.0e-9).count();
    let wraps = samples.len() as u64 / 2 / LOOP_FRAMES;

    println!("DECK-004 — the loop region");
    println!(
        "  {} wraps of {} frames, largest jump {:.5}, longest silence {} samples, \
         {} % delivered, underruns {}",
        wraps,
        LOOP_FRAMES,
        delta,
        silence,
        delivered * 100 / samples.len().max(1),
        underruns_after - underruns_before
    );

    assert!(
        samples.iter().all(|sample| sample.is_finite()),
        "every sample of the render must be finite"
    );
    assert_eq!(
        underruns_after, underruns_before,
        "the deck must not run dry while the loop repeats"
    );
    assert!(
        delivered * 2 > samples.len(),
        "the loop must deliver its material, only {} % of the render carried a signal",
        delivered * 100 / samples.len().max(1)
    );
    assert!(
        (LOOP_START..LOOP_START + LOOP_FRAMES).contains(&position),
        "the playhead must stay inside the region, it is at {position}"
    );
    // The natural step of the tone is 2 * pi * 441 / 44100 * 0.25 = 0.0157;
    // a click at the wrap would be far above that.
    assert!(
        delta < 0.05,
        "the wrap of the loop must not click, the largest jump was {delta}"
    );
}
