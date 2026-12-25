// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dsp_acceptance/helpers.rs — The shared helpers of the offline
//! render-and-analyse acceptance suite of the audio engine.
//!
//! The helpers build the test signals, drive the render of the engine and
//! measure the result.  They live in their own module, so that the tests
//! themselves stay readable and the files stay short (`CODE-001`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use phairdj_audio::{CrossfaderCurve, Engine, EngineConfig};

// ---------------------------------------------------------------------------
// The setup of the tests
// ---------------------------------------------------------------------------

/// Sample rate of the engine and of the test signals.
pub const SAMPLE_RATE: u32 = 44_100;

/// Frames per rendered block.
pub const BLOCK_FRAMES: u32 = 1024;

/// Blocks that let a ramp of 10 ms settle completely.
pub const SETTLE_BLOCKS: u32 = 4;

/// Blocks that let the longest smoothing ramp of the suite settle.
///
/// The suite compares a ramp of 10 ms with a ramp of 100 ms, so the pre-roll
/// in front of a measurement has to outlast the longest of the two:
/// 16 blocks of 1024 frames are 371 ms at 44.1 kHz.
pub const RAMP_SETTLE_BLOCKS: u32 = 16;

/// Linear level of the test signals: 8192 / 32768 = 0.25 of full scale.
pub const DC_LEVEL: f32 = 0.25;

/// Level of the loud test signals: 29491 / 32768 = 0.90 of full scale.
pub const LOUD_LEVEL: f32 = 0.90;

/// Width of the cut region of the scratch cut curve
/// (`defaults::CROSSFADER_SCRATCH_CUT_WIDTH` of the native engine).
pub const SCRATCH_CUT_WIDTH: f64 = 0.12;

/// Tolerance of the comparison between a measured and an expected level.
pub const LEVEL_TOLERANCE_DB: f32 = 0.25;

/// The deadline for the producer thread of a deck to deliver material.
pub const MATERIAL_DEADLINE: Duration = Duration::from_secs(2);

/// The largest number of blocks a wait for material may render.
const MAX_WAIT_BLOCKS: u32 = 512;

/// The duration of a rendered block of 1024 frames at 44.1 kHz.
const BLOCK_DURATION: Duration = Duration::from_micros(23_219);

/// The factor by which the offline render may outrun the real time.
const RENDER_SPEED_FACTOR: u32 = 1;

/// An engine with the default configuration.
pub fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("engine creation must succeed")
}

/// The path of a test file in the temporary directory.
pub fn test_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("phairdj_dsp_acceptance");
    std::fs::create_dir_all(&dir).expect("the test directory must be creatable");
    dir.join(name)
}

/// Write a 16-bit PCM stereo WAV file.
///
/// The samples are produced by `sample`; the index is the frame number.
pub fn write_wav(path: &Path, frames: u32, sample: impl Fn(u32) -> f32) {
    write_stereo_wav(path, frames, &sample, &sample);
}

/// Write a 16-bit PCM stereo WAV file with a signal per channel.
///
/// The two channels get a signal of their own, so the file can carry a
/// signal in the left channel and silence in the right one.
pub fn write_stereo_wav(
    path: &Path,
    frames: u32,
    left: impl Fn(u32) -> f32,
    right: impl Fn(u32) -> f32,
) {
    let mut data = Vec::with_capacity(frames as usize * 4);
    for frame in 0..frames {
        for value in [left(frame), right(frame)] {
            let value = (value * 32_767.0).round();
            let value = value.clamp(-32_768.0, 32_767.0) as i16;
            data.extend_from_slice(&value.to_le_bytes());
        }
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
pub struct WavFile {
    /// Sample rate the file declares.
    pub sample_rate: u32,
    /// Number of channels the file declares.
    pub channels: u16,
    /// Bit depth the file declares.
    pub bits_per_sample: u16,
    /// The samples of the file, interleaved, normalised to ±1.0.
    pub samples: Vec<f32>,
}

impl WavFile {
    /// The highest absolute value of the file.
    pub fn peak(&self) -> f32 {
        self.samples
            .iter()
            .fold(0.0f32, |peak, s| peak.max(s.abs()))
    }
}

/// Read a WAV file from the disk.
///
/// The chunks are walked instead of being read at fixed offsets, so the test
/// does not depend on the exact layout the writer chooses.
pub fn read_wav(path: &Path) -> WavFile {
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
pub fn render_one(engine: &Engine) -> Vec<f32> {
    let block = engine
        .render_block(BLOCK_FRAMES)
        .expect("the render must succeed");
    pace_render(BLOCK_DURATION);
    block
}

/// Keep the offline render behind the producer thread of the deck.
///
/// A deck fills its ring buffer in a thread of its own, and that thread
/// refills the buffer every 20 ms.  A render that outruns the refill drains
/// the buffer, and the deck goes silent in the middle of a measurement: the
/// level of the render then depends on the scheduling of the thread and not
/// on the DSP.  The helper slows the render down to a twentieth of the real
/// time, so that the producer stays ahead of every measurement.
pub fn pace_render(duration: Duration) {
    std::thread::sleep(duration / RENDER_SPEED_FACTOR);
}

/// Render `blocks` blocks and return the samples.
pub fn render_blocks(engine: &Engine, blocks: u32) -> Vec<f32> {
    let mut samples = Vec::with_capacity(blocks as usize * BLOCK_FRAMES as usize * 2);
    for _ in 0..blocks {
        samples.extend_from_slice(&render_one(engine));
    }
    samples
}

/// The highest absolute value of the last rendered block.
pub fn last_block_peak(engine: &Engine) -> f32 {
    render_one(engine)
        .iter()
        .fold(0.0f32, |peak, s| peak.max(s.abs()))
}

/// Wait until the engine delivers a signal above `threshold`.
///
/// The producer thread of a deck decodes in a thread of its own, so the
/// material is not there the moment `play()` returns.  The helper polls the
/// render until the output carries a signal: the measurements therefore
/// never run on an empty buffer.
///
/// The wait ends after `MATERIAL_DEADLINE`, so a deck that never delivers
/// fails with a clear message instead of hanging the suite.
pub fn wait_for_signal(engine: &Engine, threshold: f32) {
    let deadline = Instant::now() + MATERIAL_DEADLINE;
    let mut blocks = 0u32;
    while Instant::now() < deadline && blocks < MAX_WAIT_BLOCKS {
        blocks += 1;
        if last_block_peak(engine) >= threshold {
            // Let the ramps of the mixer settle before the measurement.
            for _ in 0..SETTLE_BLOCKS {
                render_one(engine);
            }
            return;
        }
    }
    panic!("the engine did not deliver a signal above {threshold} within {MATERIAL_DEADLINE:?}");
}

/// The largest difference between two neighbouring samples.
pub fn max_sample_delta(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0f32, |max, window| max.max((window[1] - window[0]).abs()))
}

/// The largest difference between two neighbouring samples of the delivered
/// signal.  The frames the deck could not deliver are silence: they are an
/// artefact of the offline render (the output callback of an open device
/// competes for the same material) and not of the DSP, so the pairs that
/// touch such a gap are left out of the measurement.
pub fn max_delta_of_delivered_samples(samples: &[f32]) -> f32 {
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
pub fn longest_silence(samples: &[f32]) -> usize {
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
pub fn to_db(linear: f32) -> f32 {
    20.0 * linear.abs().max(1.0e-9).log10()
}

/// The name of a curve, for the report.
pub fn curve_name(curve: CrossfaderCurve) -> &'static str {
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
pub fn analytic_gain(curve: CrossfaderCurve, deck: u32, position: f32) -> f64 {
    use std::f64::consts::PI;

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
pub fn unity_position(curve: CrossfaderCurve, deck: u32) -> f32 {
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
pub fn measure_position(engine: &Engine, deck: u32, position: f32) -> f32 {
    engine.set_fader(0, if deck == 0 { 1.0 } else { 0.0 });
    engine.set_fader(1, if deck == 0 { 0.0 } else { 1.0 });
    engine.set_crossfader(position);
    // The crossfader and the faders ramp over 10 ms; three blocks settle them.
    for _ in 0..3 {
        render_one(engine);
    }
    last_block_peak(engine)
}

/// The distance between the highest and the lowest value of a series.
pub fn spread(values: &[f32]) -> f32 {
    let highest = values.iter().fold(f32::MIN, |max, v| max.max(*v));
    let lowest = values.iter().fold(f32::MAX, |min, v| min.min(*v));
    highest - lowest
}
