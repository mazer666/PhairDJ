// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dsp_acceptance/crossfader_blend.rs — The audible blend of two decks
//! under the three curves of the crossfader.
//!
//! The crossfader test of `main.rs` measures the curves with one deck at a
//! time, so it proves the gain of a deck in isolation.  This file measures
//! the *blend*: two decks play at the same time, both faders are open, and
//! the crossfader sits at the quarter point of the travel.  The render must
//! carry the analytic sum of the two decks for every curve, and the three
//! curves must be told apart in that sum.
//!
//! Deck A carries a constant level and Deck B a tone of another frequency,
//! so the two contributions can be told apart in the render: the constant
//! part is the mean of the samples, the tone is its own bin of the discrete
//! Fourier transform, and the root mean square of the render is the sum of
//! the powers of the two.  The tone completes a whole number of cycles in a
//! block of 1024 frames, so its bin measures its amplitude exactly.
//!
//! The measurement runs on blocks in which both decks delivered every frame
//! (`priming::render_full_blocks`), so a block without material can never
//! be mistaken for a curve that shapes the output differently.

use phairdj_audio::{CrossfaderCurve, Engine};

use crate::helpers::{
    analytic_gain, curve_name, engine, test_path, to_db, wait_for_signal, write_wav, BLOCK_FRAMES,
    SAMPLE_RATE,
};
use crate::priming::{render_full_blocks, settle_blocks};

/// The position of the crossfader under test: the quarter point of the
/// travel.
const CROSSFADER_POSITION: f32 = 0.25;

/// The level of the constant signal of Deck A.
const DECK_A_LEVEL: f32 = 0.25;

/// The amplitude of the tone of Deck B.
const DECK_B_AMPLITUDE: f32 = 0.25;

/// The bin of the tone of Deck B: 32 cycles in a block of 1024 frames.
///
/// The tone therefore completes a whole number of cycles in every block of
/// the render, whatever the phase at which the block starts.
const TONE_BIN: u32 = 32;

/// The frequency of the tone of Deck B in Hz.
const TONE_FREQUENCY: f64 = TONE_BIN as f64 * SAMPLE_RATE as f64 / BLOCK_FRAMES as f64;

/// The blocks the measurement of a curve averages over.
const MEASURE_BLOCKS: u32 = 8;

/// The tolerance of the comparison between a measured and an expected
/// level.
///
/// The deviation of a block is measured against the analytic value of the
/// curve, so the tolerance bounds the error of the whole chain: the
/// quantisation of the test files, the residue of the ramp of the
/// crossfader gain and the arithmetic of the transform.  The tolerance is
/// 0.001 of full scale — about 50 times the deviation the chain shows on
/// the reference machine, and still far below the distance of 0.019 that
/// keeps the three curves apart.
const LEVEL_TOLERANCE: f32 = 0.001;

/// The smallest distance two curves must keep from each other.
///
/// The three curves are 0.019 apart at the closest (the constant part of
/// Deck A under the linear curve and under the ScratchCut curve), so a
/// distance of 0.015 keeps a wrong curve from passing as the right one.
const SEPARATION: f32 = 0.015;

/// The knee of the master limiter, as a fraction of its ceiling.
///
/// The ceiling is `defaults::LIMITER_CEILING` (0.966) and the knee is
/// `defaults::LIMITER_KNEE_RATIO` (0.8) of it.  The blend must stay below
/// the knee, otherwise the limiter shapes the render and the measurement
/// would no longer be the sum of the two decks.
const LIMITER_KNEE: f32 = 0.8 * 0.966;

/// The three parts of a rendered block.
struct BlockParts {
    /// The mean of the samples: the contribution of the constant deck.
    constant: f32,
    /// The amplitude of the tone: the contribution of the tone deck.
    tone: f32,
    /// The root mean square of the samples.
    rms: f32,
    /// The highest absolute value of the samples.
    peak: f32,
}

/// The measured blend of the two decks under one curve.
struct Blend {
    /// The constant part of the render, averaged over the blocks.
    constant: f32,
    /// The amplitude of the tone, averaged over the blocks.
    tone: f32,
    /// The root mean square of the render, averaged over the blocks.
    rms: f32,
    /// The highest absolute value of the render.
    peak: f32,
    /// The largest deviation of a block from the expected constant part.
    constant_deviation: f32,
    /// The largest deviation of a block from the expected tone amplitude.
    tone_deviation: f32,
    /// The largest deviation of a block from the expected root mean square.
    rms_deviation: f32,
}

/// The amplitude of the tone in a block of samples.
///
/// The tone sits exactly in the bin `TONE_BIN` of the discrete Fourier
/// transform, so the magnitude of that bin is half the amplitude of the
/// tone.  The phase at which the block starts does not matter.
fn tone_amplitude(samples: &[f32]) -> f32 {
    let count = samples.len() as f64;
    let omega = 2.0 * std::f64::consts::PI * TONE_BIN as f64 / count;
    let mut real = 0.0f64;
    let mut imaginary = 0.0f64;
    for (index, sample) in samples.iter().enumerate() {
        let phase = omega * index as f64;
        real += *sample as f64 * phase.cos();
        imaginary -= *sample as f64 * phase.sin();
    }
    (2.0 * (real * real + imaginary * imaginary).sqrt() / count) as f32
}

/// Split a rendered block into its constant part, its tone and its power.
///
/// The master output is interleaved stereo.  Both decks play the same
/// signal in both channels, so the left channel carries the whole blend.
fn split_block(block: &[f32]) -> BlockParts {
    let left: Vec<f32> = block.iter().step_by(2).copied().collect();
    let count = left.len() as f64;
    let sum: f64 = left.iter().map(|sample| *sample as f64).sum();
    let squares: f64 = left
        .iter()
        .map(|sample| (*sample as f64) * (*sample as f64))
        .sum();

    BlockParts {
        constant: (sum / count) as f32,
        tone: tone_amplitude(&left),
        rms: (squares / count).sqrt() as f32,
        peak: block.iter().fold(0.0f32, |peak, s| peak.max(s.abs())),
    }
}

/// The expected blend of the two decks under a curve at the quarter point.
///
/// The constant deck and the tone deck carry the gain of their own side of
/// the crossfader, and the power of the render is the sum of the powers of
/// the two contributions.
fn expected_blend(curve: CrossfaderCurve) -> (f32, f32, f32) {
    let gain_a = analytic_gain(curve, 0, CROSSFADER_POSITION) as f32;
    let gain_b = analytic_gain(curve, 1, CROSSFADER_POSITION) as f32;
    let constant = gain_a * DECK_A_LEVEL;
    let tone = gain_b * DECK_B_AMPLITUDE;
    let rms = (constant * constant + tone * tone / 2.0).sqrt();
    (constant, tone, rms)
}

/// Measure the blend of the two decks under a curve.
///
/// The curve and the position of the crossfader are set, the ramp of the
/// gain is given the pre-roll of the settling helper, and the measurement
/// runs on the blocks that follow it.  Every block of the measurement is
/// compared with the expected blend, so a single block that does not
/// follow the curve fails the test.
fn measure_blend(engine: &Engine, curve: CrossfaderCurve) -> Blend {
    engine
        .set_crossfader_curve(curve)
        .expect("the curve must be accepted");
    engine.set_crossfader(CROSSFADER_POSITION);

    // The crossfader gain is ramped; the pre-roll of the settling helper
    // covers six time constants of the ramp time of ten milliseconds.
    let _ = render_full_blocks(engine, &[0, 1], settle_blocks(10.0));

    let (expected_constant, expected_tone, expected_rms) = expected_blend(curve);
    let samples = render_full_blocks(engine, &[0, 1], MEASURE_BLOCKS);

    let mut constant = 0.0f32;
    let mut tone = 0.0f32;
    let mut rms = 0.0f32;
    let mut peak = 0.0f32;
    let mut constant_deviation = 0.0f32;
    let mut tone_deviation = 0.0f32;
    let mut rms_deviation = 0.0f32;

    for block in samples.chunks(BLOCK_FRAMES as usize * 2) {
        let parts = split_block(block);
        constant += parts.constant;
        tone += parts.tone;
        rms += parts.rms;
        peak = peak.max(parts.peak);
        constant_deviation = constant_deviation.max((parts.constant - expected_constant).abs());
        tone_deviation = tone_deviation.max((parts.tone - expected_tone).abs());
        rms_deviation = rms_deviation.max((parts.rms - expected_rms).abs());
    }

    let blocks = MEASURE_BLOCKS as f32;
    Blend {
        constant: constant / blocks,
        tone: tone / blocks,
        rms: rms / blocks,
        peak,
        constant_deviation,
        tone_deviation,
        rms_deviation,
    }
}

/// The distance between the two closest of a series of values.
fn smallest_gap(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("the values must be comparable"));
    sorted
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .fold(f32::MAX, |smallest, gap| smallest.min(gap))
}

/// MIXER-003 — the audible blend of two decks follows the analytic sum of
/// the curve.
///
/// Two decks play at the same time with both faders open and the
/// crossfader at the quarter point of the travel.  For every curve the
/// render must carry the constant part of Deck A, the tone of Deck B and
/// the root mean square of their sum, as the formula of the curve
/// predicts.  The three curves must be told apart in that sum.
#[test]
fn the_two_decks_are_blended_by_the_analytic_sum_of_the_curve() {
    let engine = engine();

    let deck_a_file = test_path("blend_deck_a.wav");
    write_wav(&deck_a_file, 60 * SAMPLE_RATE, |_| DECK_A_LEVEL);

    let deck_b_file = test_path("blend_deck_b.wav");
    write_wav(&deck_b_file, 60 * SAMPLE_RATE, |frame| {
        let phase =
            2.0 * std::f64::consts::PI * TONE_BIN as f64 * frame as f64 / BLOCK_FRAMES as f64;
        (DECK_B_AMPLITUDE as f64 * phase.sin()) as f32
    });

    engine
        .load(0, &deck_a_file)
        .expect("deck A must load the file");
    engine
        .load(1, &deck_b_file)
        .expect("deck B must load the file");
    engine.set_fader(0, 1.0);
    engine.set_fader(1, 1.0);
    engine.set_master_gain(1.0);
    engine.set_crossfader(CROSSFADER_POSITION);
    engine.play(0).expect("deck A must start");
    engine.play(1).expect("deck B must start");
    wait_for_signal(&engine, 0.1);

    println!("MIXER-003 — the audible blend of two decks at the quarter point");
    println!(
        "  deck A: a constant level of {DECK_A_LEVEL}, deck B: a tone of \
         {TONE_FREQUENCY:.3} Hz and an amplitude of {DECK_B_AMPLITUDE}"
    );

    let mut blends: Vec<Blend> = Vec::new();

    for curve in CrossfaderCurve::ALL {
        let blend = measure_blend(&engine, curve);
        let (expected_constant, expected_tone, expected_rms) = expected_blend(curve);

        println!(
            "  {:<16} deck A {:>9.6} (expected {:>9.6})   deck B {:>9.6} (expected {:>9.6})   \
             RMS {:>9.6} (expected {:>9.6})",
            curve_name(curve),
            blend.constant,
            expected_constant,
            blend.tone,
            expected_tone,
            blend.rms,
            expected_rms
        );
        println!(
            "  {:<16} the largest deviation of a block: {:>10.8} (deck A), {:>10.8} (deck B), \
             {:>10.8} (RMS)",
            "", blend.constant_deviation, blend.tone_deviation, blend.rms_deviation
        );

        // The limiter must not shape the render, or the measurement would
        // no longer be the sum of the two decks.
        assert!(
            blend.peak < LIMITER_KNEE,
            "the blend of the {} curve must stay below the knee of the limiter, got a peak of {}",
            curve_name(curve),
            blend.peak
        );

        assert!(
            blend.constant_deviation <= LEVEL_TOLERANCE,
            "the constant part of the {} curve must be {expected_constant:.5}, the largest \
             deviation of a block was {}",
            curve_name(curve),
            blend.constant_deviation
        );
        assert!(
            blend.tone_deviation <= LEVEL_TOLERANCE,
            "the tone of the {} curve must be {expected_tone:.5}, the largest deviation of a \
             block was {}",
            curve_name(curve),
            blend.tone_deviation
        );
        assert!(
            blend.rms_deviation <= LEVEL_TOLERANCE,
            "the RMS of the {} curve must be {expected_rms:.5}, the largest deviation of a block \
             was {}",
            curve_name(curve),
            blend.rms_deviation
        );

        blends.push(blend);
    }

    // The three curves must be told apart in the blend.
    let constants: Vec<f32> = blends.iter().map(|blend| blend.constant).collect();
    let tones: Vec<f32> = blends.iter().map(|blend| blend.tone).collect();
    let rms_values: Vec<f32> = blends.iter().map(|blend| blend.rms).collect();

    let gap_constant = smallest_gap(&constants);
    let gap_tone = smallest_gap(&tones);
    let gap_rms = smallest_gap(&rms_values);

    let highest_rms = rms_values.iter().fold(f32::MIN, |a, b| a.max(*b));
    let lowest_rms = rms_values.iter().fold(f32::MAX, |a, b| a.min(*b));

    println!(
        "  the smallest distance between two curves: deck A {gap_constant:.5}, deck B \
         {gap_tone:.5}, RMS {gap_rms:.5} ({:.2} dB between the quietest and the loudest)",
        to_db(highest_rms / lowest_rms)
    );

    assert!(
        gap_constant >= SEPARATION,
        "the constant part of the curves must stay {SEPARATION} apart, the smallest distance \
         was {gap_constant:.5}"
    );
    assert!(
        gap_tone >= SEPARATION,
        "the tone of the curves must stay {SEPARATION} apart, the smallest distance was \
         {gap_tone:.5}"
    );
    assert!(
        gap_rms >= SEPARATION,
        "the RMS of the curves must stay {SEPARATION} apart, the smallest distance was \
         {gap_rms:.5}"
    );
}
