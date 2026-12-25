// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dsp_acceptance/priming.rs — The deterministic priming of the offline
//! render of the acceptance suite.
//!
//! A deck decodes its file in a thread of its own and keeps the material in
//! a ring buffer.  The offline render consumes that buffer, and a block in
//! which the deck could not deliver every frame carries silence.  A
//! measurement on such a block depends on the scheduling of the producer
//! thread and not on the DSP, so it is not reproducible.
//!
//! The helpers of this module render a block only when every deck has
//! delivered all of it.  The wait for the material ends after a deadline,
//! so a deck that never delivers fails with a clear message instead of
//! hanging the suite.  Nothing in the module guesses a sleep duration: the
//! producer thread of the deck decides when the material is there, and the
//! helpers observe it through the playhead of the deck.

use std::time::Instant;

use phairdj_audio::Engine;

use crate::helpers::{render_one, BLOCK_FRAMES, MATERIAL_DEADLINE, SAMPLE_RATE};

/// The number of time constants a ramp needs to settle.
///
/// The engine smooths a parameter with a one-pole filter: after one time
/// constant the value has covered 63 % of the distance to the target, after
/// six time constants more than 99 % of it.
pub const SETTLE_TIME_CONSTANTS: f32 = 6.0;

/// The blocks that let a ramp of `smoothing_ms` settle completely.
///
/// The pre-roll of a measurement has to outlast the smoothing time under
/// test, otherwise the level "before" the change is taken while the
/// parameter still moves.  Six time constants are the settling criterion
/// of the engine itself.
pub fn settle_blocks(smoothing_ms: f32) -> u32 {
    let frames = SETTLE_TIME_CONSTANTS * smoothing_ms / 1000.0 * SAMPLE_RATE as f32;
    ((frames / BLOCK_FRAMES as f32).ceil() as u32).max(1)
}

/// The playhead of every listed deck.
fn playheads(engine: &Engine, decks: &[u32]) -> Vec<u64> {
    decks.iter().map(|deck| engine.position(*deck)).collect()
}

/// True if every listed deck delivered at least `frames` frames.
///
/// The playhead of a deck only moves when the deck delivered material, so
/// it is the proof that the ring buffer of the deck carried the block.
fn delivered(engine: &Engine, decks: &[u32], before: &[u64], frames: u64) -> bool {
    decks
        .iter()
        .zip(before.iter())
        .all(|(deck, start)| engine.position(*deck).saturating_sub(*start) >= frames)
}

/// Render one block in which every listed deck delivered every frame.
///
/// The block is rendered again while a deck delivered less than the
/// requested frames: the producer thread of the deck needs a moment to
/// refill the buffer.  The wait ends after `MATERIAL_DEADLINE`, so a deck
/// that never delivers fails with a clear message instead of hanging the
/// suite.
pub fn render_full_block(engine: &Engine, decks: &[u32]) -> Vec<f32> {
    let deadline = Instant::now() + MATERIAL_DEADLINE;
    loop {
        let before = playheads(engine, decks);
        let block = render_one(engine);
        if delivered(engine, decks, &before, BLOCK_FRAMES as u64) {
            return block;
        }
        if Instant::now() >= deadline {
            panic!(
                "the decks {decks:?} did not deliver {BLOCK_FRAMES} frames within {MATERIAL_DEADLINE:?}"
            );
        }
    }
}

/// Render `blocks` blocks in which every listed deck delivered every frame.
///
/// The samples of the blocks are returned in one vector, so a caller can
/// measure the whole render.
pub fn render_full_blocks(engine: &Engine, decks: &[u32], blocks: u32) -> Vec<f32> {
    let mut samples = Vec::with_capacity(blocks as usize * BLOCK_FRAMES as usize * 2);
    for _ in 0..blocks {
        samples.extend_from_slice(&render_full_block(engine, decks));
    }
    samples
}

/// The highest absolute value of a block.
pub fn peak_of(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()))
}

/// The highest absolute value of a block in which every listed deck
/// delivered every frame.
///
/// The blocks in front of the measurement let the ramps of the mixer
/// settle; the last block is the measurement itself.
pub fn settled_peak(engine: &Engine, decks: &[u32], settle_blocks: u32) -> f32 {
    for _ in 0..settle_blocks {
        render_full_block(engine, decks);
    }
    peak_of(&render_full_block(engine, decks))
}

/// Render a window of `frames` frames in which every listed deck delivered
/// every frame.
///
/// The window is rendered in one call, so that a callback of an open audio
/// device cannot advance a ramp between two calls.  The call returns
/// `None` when a deck did not deliver the whole window: the caller then
/// repeats the measurement from its beginning.
pub fn render_window(engine: &Engine, decks: &[u32], frames: u32) -> Option<Vec<f32>> {
    let before = playheads(engine, decks);
    let window = engine
        .render_block(frames)
        .expect("the render must succeed");
    if delivered(engine, decks, &before, frames as u64) {
        Some(window)
    } else {
        None
    }
}
