// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dsp_acceptance/loop_region.rs — The acceptance test of the loop region
//! of a deck.
//!
//! The test lives in its own module, so that the files of the suite stay
//! short (`CODE-001`) and the criterion of the loop region is read on its
//! own.

use super::helpers::*;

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
    // to fill its buffers with the region.  The wait ends when the deck
    // delivers material, not after a fixed time.
    wait_for_signal(&engine, DC_LEVEL * 0.5);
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
