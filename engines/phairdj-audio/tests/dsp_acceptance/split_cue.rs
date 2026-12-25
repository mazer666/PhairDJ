// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dsp_acceptance/split_cue.rs — The split cue of the headphone bus
//! (MIXER-010).
//!
//! The cue bus is the second monitor mix of the engine.  With the split
//! engaged the left channel of the headphones carries the cue bus — the
//! cued decks — and the right channel carries the master bus.  Both sides
//! are folded to mono, so a difference between the two channels of a source
//! cannot leak into the other ear.
//!
//! The test measures the two channels of the cue bus in an offline render
//! of the real engine (`Engine::render_cue_block()`); the native library is
//! linked dynamically, so the numbers come from the real DSP and not from a
//! mock.  Two decks play at the same time:
//!
//!   * Deck A is cued and its channel fader is closed — it is only audible
//!     in the headphones.  Its file carries a different level in the left
//!     and in the right channel, so the mono fold of the split cue can be
//!     told apart from the two channels themselves.
//!   * Deck B is not cued, its fader is open and the crossfader sits on it,
//!     so it reaches the master bus alone.
//!
//! With the split engaged the left channel must carry the mono sum of Deck
//! A (0.1875) and the right channel the mono sum of Deck B (0.5), and
//! neither channel may carry a part of the other deck.  Releasing the split
//! brings the normal blend back: both channels carry the cue signal and the
//! master signal, mixed with the cue blend.
//!
//! Every block of the measurement is rendered only when both decks
//! delivered every frame, so a block without material can never be mistaken
//! for a routing that is wrong.

use std::time::{Duration, Instant};

use phairdj_audio::Engine;

use crate::helpers::{
    engine, pace_render, test_path, to_db, wait_for_signal, write_stereo_wav, BLOCK_FRAMES,
    SAMPLE_RATE,
};

/// The level of the left channel of the file of the cued deck.
const CUE_DECK_LEFT: f32 = 0.25;

/// The level of the right channel of the file of the cued deck.
const CUE_DECK_RIGHT: f32 = 0.125;

/// The level of both channels of the file of the deck on the master bus.
const MASTER_DECK_LEVEL: f32 = 0.5;

/// The mono sum of the cued deck.
///
/// The split cue folds the cue bus to mono, so this is the level the left
/// channel of the headphones carries while the split is engaged.
const CUE_MONO: f32 = 0.5 * (CUE_DECK_LEFT + CUE_DECK_RIGHT);

/// The mono sum of the deck on the master bus.
///
/// The split cue folds the master bus to mono as well, so this is the level
/// the right channel of the headphones carries while the split is engaged.
const MASTER_MONO: f32 = MASTER_DECK_LEVEL;

/// The blend of the cue bus in the normal (not split) mode.
///
/// The cue bus mixes the cue signal (1.0 − blend) with the master signal
/// (blend); a blend of 0.5 puts both signals on both channels.
const CUE_BLEND: f32 = 0.5;

/// The gain of the cue bus: unity, so the levels of the measurement are the
/// levels of the sources.
const CUE_GAIN: f32 = 1.0;

/// The blocks that let every ramp of the mixer settle completely.
///
/// The longest ramp of the suite is the ramp time of the mixer (10 ms) and
/// one block of 1024 frames is 23 ms: twelve blocks are 28 time constants
/// of the ramp, so the residue of a ramp is below 1e-12 of its distance and
/// the deviation of a measured level is the routing and not the ramp.
const SETTLE_BLOCKS: u32 = 12;

/// The blocks the measurement averages over.
const MEASURE_BLOCKS: u32 = 8;

/// The tolerance of the comparison between a measured and an expected level.
///
/// The tolerance bounds the error of the whole chain: the quantisation of
/// the test files, the residue of the ramps and the arithmetic of the fold.
const LEVEL_TOLERANCE: f32 = 0.002;

/// The largest level a source may reach in the wrong channel.
///
/// The leakage of a deck is measured relative to the level of that deck, so
/// the limit is a distance in decibels: a source that is 60 dB below its own
/// level in the wrong channel is inaudible there.
const LEAKAGE_LIMIT_DB: f32 = -60.0;

/// The duration of a rendered block of 1024 frames at 44.1 kHz.
const BLOCK_DURATION: Duration = Duration::from_micros(23_219);

/// The deadline for the producer thread of a deck to deliver material.
const MATERIAL_DEADLINE: Duration = Duration::from_secs(2);

/// The levels of the two channels of the cue bus.
struct CueLevels {
    /// The mean level of the left channel over the measured blocks.
    left: f32,
    /// The mean level of the right channel over the measured blocks.
    right: f32,
    /// The largest deviation of a block from the expected left level.
    left_deviation: f32,
    /// The largest deviation of a block from the expected right level.
    right_deviation: f32,
}

impl CueLevels {
    /// The distance between the two channels of the headphones.
    fn separation_db(&self) -> f32 {
        to_db(self.right / self.left)
    }
}

/// Render one block of the cue bus in which every listed deck delivered
/// every frame.
///
/// The block is rendered again while a deck delivered less than the
/// requested frames: the producer thread of the deck needs a moment to
/// refill its buffer.  The wait ends after a deadline, so a deck that never
/// delivers fails with a clear message instead of hanging the suite.
fn render_cue_full_block(engine: &Engine, decks: &[u32]) -> Vec<f32> {
    let deadline = Instant::now() + MATERIAL_DEADLINE;
    loop {
        let before: Vec<u64> = decks.iter().map(|deck| engine.position(*deck)).collect();
        let block = engine
            .render_cue_block(BLOCK_FRAMES)
            .expect("the cue render must succeed");
        pace_render(BLOCK_DURATION);

        // The playhead of a deck only moves when the deck delivered
        // material, so it is the proof that the ring buffer of the deck
        // carried the block.
        let delivered = decks.iter().zip(before.iter()).all(|(deck, start)| {
            engine.position(*deck).saturating_sub(*start) >= BLOCK_FRAMES as u64
        });
        if delivered {
            return block;
        }
        if Instant::now() >= deadline {
            panic!(
                "the decks {decks:?} did not deliver {BLOCK_FRAMES} frames within \
                 {MATERIAL_DEADLINE:?}"
            );
        }
    }
}

/// The mean level of the two channels of an interleaved block.
fn channel_means(block: &[f32]) -> (f32, f32) {
    let mut left = 0.0f64;
    let mut right = 0.0f64;
    let mut frames = 0.0f64;
    for frame in block.chunks(2) {
        left += frame[0] as f64;
        right += frame[1] as f64;
        frames += 1.0;
    }
    ((left / frames) as f32, (right / frames) as f32)
}

/// Measure the two channels of the cue bus.
///
/// The blocks are rendered in which every deck delivered every frame, and
/// the deviation of a block from the expected level is measured as well, so
/// a single block that does not follow the routing fails the test.
fn measure_cue(
    engine: &Engine,
    decks: &[u32],
    expected_left: f32,
    expected_right: f32,
    blocks: u32,
) -> CueLevels {
    let mut left_sum = 0.0f64;
    let mut right_sum = 0.0f64;
    let mut left_deviation = 0.0f32;
    let mut right_deviation = 0.0f32;

    for _ in 0..blocks {
        let block = render_cue_full_block(engine, decks);
        let (left, right) = channel_means(&block);
        left_sum += left as f64;
        right_sum += right as f64;
        left_deviation = left_deviation.max((left - expected_left).abs());
        right_deviation = right_deviation.max((right - expected_right).abs());
    }

    let count = blocks as f64;
    CueLevels {
        left: (left_sum / count) as f32,
        right: (right_sum / count) as f32,
        left_deviation,
        right_deviation,
    }
}

/// The level of a leakage in decibels, relative to the level of the source
/// that leaks.
fn leakage_db(deviation: f32, source_level: f32) -> f32 {
    to_db(deviation / source_level)
}

/// MIXER-010 — the split cue separates the cue bus from the master bus.
///
/// With the split engaged the left channel of the headphones carries the
/// cued deck and the right channel the deck on the master bus, and neither
/// channel carries a part of the other deck.  Releasing the split brings
/// the normal stereo blend back.
#[test]
fn the_split_cue_separates_the_cue_bus_from_the_master_bus() {
    let engine = engine();

    // The cued deck carries a different level in each channel, so the mono
    // fold of the split cue can be told apart from the channels themselves.
    let cue_file = test_path("split_cue_deck_a.wav");
    write_stereo_wav(
        &cue_file,
        60 * SAMPLE_RATE,
        |_| CUE_DECK_LEFT,
        |_| CUE_DECK_RIGHT,
    );

    // The deck on the master bus carries the same level in both channels,
    // so its mono sum is the level of the file.
    let master_file = test_path("split_cue_deck_b.wav");
    write_stereo_wav(
        &master_file,
        60 * SAMPLE_RATE,
        |_| MASTER_DECK_LEVEL,
        |_| MASTER_DECK_LEVEL,
    );

    engine
        .load(0, &cue_file)
        .expect("deck A must load the file");
    engine
        .load(1, &master_file)
        .expect("deck B must load the file");

    // Deck A is cued and its fader is closed: it is only audible in the
    // headphones.  Deck B is not cued and its fader is open.
    engine
        .set_deck_cue(0, true)
        .expect("the cue source of the deck must be accepted");
    assert!(engine.is_deck_cue(0), "deck A must feed the cue bus");
    assert!(!engine.is_deck_cue(1), "deck B must not feed the cue bus");
    engine.set_fader(0, 0.0);
    engine.set_fader(1, 1.0);

    // The crossfader sits on deck B, so only deck B reaches the master.
    engine.set_crossfader(1.0);
    engine.set_master_gain(1.0);
    engine.set_cue_gain(CUE_GAIN);
    engine.set_cue_mix(CUE_BLEND);

    engine.play(0).expect("deck A must start");
    engine.play(1).expect("deck B must start");
    wait_for_signal(&engine, 0.1);

    println!("MIXER-010 — the split cue of the headphone bus (offline render)");
    println!(
        "  deck A (cued, fader closed): left {CUE_DECK_LEFT}, right {CUE_DECK_RIGHT} \
         → mono sum {CUE_MONO}"
    );
    println!(
        "  deck B (master bus): {MASTER_DECK_LEVEL} in both channels → mono sum {MASTER_MONO}"
    );
    println!("  the cue gain is {CUE_GAIN}, the cue blend is {CUE_BLEND}");

    // --- The split engaged ---------------------------------------------
    engine.set_cue_split(true);
    assert!(engine.is_cue_split(), "the split cue must be engaged");

    // The ramps of the mixer settle before the measurement.
    for _ in 0..SETTLE_BLOCKS {
        render_cue_full_block(&engine, &[0, 1]);
    }

    let split = measure_cue(&engine, &[0, 1], CUE_MONO, MASTER_MONO, MEASURE_BLOCKS);

    // The deck on the master bus must not reach the left channel of the
    // headphones, and the cued deck must not reach the right one.
    let master_into_cue = leakage_db(split.left_deviation, MASTER_DECK_LEVEL);
    let cue_into_master = leakage_db(split.right_deviation, CUE_MONO);

    println!(
        "  split engaged:  left {:>9.6} (expected {CUE_MONO:>9.6}), right {:>9.6} \
         (expected {MASTER_MONO:>9.6})",
        split.left, split.right
    );
    println!(
        "                 the largest deviation of a block: {:>10.8} (left), {:>10.8} (right)",
        split.left_deviation, split.right_deviation
    );
    println!(
        "                 the leakage: deck B into the left channel {master_into_cue:.2} dB, \
         deck A into the right channel {cue_into_master:.2} dB"
    );
    println!(
        "                 the distance between the two channels: {:.2} dB",
        split.separation_db()
    );

    assert!(
        split.left_deviation <= LEVEL_TOLERANCE,
        "the left channel of the headphones must carry the cue signal {CUE_MONO:.6}, the largest \
         deviation of a block was {}",
        split.left_deviation
    );
    assert!(
        split.right_deviation <= LEVEL_TOLERANCE,
        "the right channel of the headphones must carry the master signal {MASTER_MONO:.6}, the \
         largest deviation of a block was {}",
        split.right_deviation
    );

    // The fold to mono: the left channel is the sum of the two channels of
    // the cued deck and not one of them.
    assert!(
        (split.left - CUE_DECK_LEFT).abs() > LEVEL_TOLERANCE
            && (split.left - CUE_DECK_RIGHT).abs() > LEVEL_TOLERANCE,
        "the left channel must be the mono sum {CUE_MONO:.6} of the cued deck, it measured {}",
        split.left
    );

    assert!(
        master_into_cue <= LEAKAGE_LIMIT_DB,
        "the deck on the master bus must not reach the left channel of the headphones: {master_into_cue:.2} dB"
    );
    assert!(
        cue_into_master <= LEAKAGE_LIMIT_DB,
        "the cued deck must not reach the right channel of the headphones: {cue_into_master:.2} dB"
    );

    // --- The split released --------------------------------------------
    engine.set_cue_split(false);
    assert!(!engine.is_cue_split(), "the split cue must be released");

    for _ in 0..SETTLE_BLOCKS {
        render_cue_full_block(&engine, &[0, 1]);
    }

    // The normal blend: both channels carry the cue signal and the master
    // signal, mixed with the cue blend.
    let expected_left = (1.0 - CUE_BLEND) * CUE_DECK_LEFT + CUE_BLEND * MASTER_DECK_LEVEL;
    let expected_right = (1.0 - CUE_BLEND) * CUE_DECK_RIGHT + CUE_BLEND * MASTER_DECK_LEVEL;
    let blend = measure_cue(
        &engine,
        &[0, 1],
        expected_left,
        expected_right,
        MEASURE_BLOCKS,
    );

    println!(
        "  split released: left {:>9.6} (expected {expected_left:>9.6}), right {:>9.6} \
         (expected {expected_right:>9.6})",
        blend.left, blend.right
    );
    println!(
        "                 the largest deviation of a block: {:>10.8} (left), {:>10.8} (right)",
        blend.left_deviation, blend.right_deviation
    );
    println!(
        "                 the distance between the two channels: {:.2} dB",
        blend.separation_db()
    );

    assert!(
        blend.left_deviation <= LEVEL_TOLERANCE,
        "the left channel of the headphones must carry the blend {expected_left:.6}, the largest \
         deviation of a block was {}",
        blend.left_deviation
    );
    assert!(
        blend.right_deviation <= LEVEL_TOLERANCE,
        "the right channel of the headphones must carry the blend {expected_right:.6}, the largest \
         deviation of a block was {}",
        blend.right_deviation
    );

    // The split is gone: the two channels carry the blend again and no
    // longer the cue signal and the master signal apart.
    assert!(
        (blend.left - CUE_MONO).abs() > LEVEL_TOLERANCE
            && (blend.right - MASTER_MONO).abs() > LEVEL_TOLERANCE,
        "the released split must bring the blend back, the channels measured {} and {}",
        blend.left,
        blend.right
    );
}
