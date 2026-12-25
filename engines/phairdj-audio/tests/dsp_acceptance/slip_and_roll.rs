// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dsp_acceptance/slip_and_roll.rs — The acceptance tests of the beat-roll
//! and of the slip mode.
//!
//! The beat-roll is a loop of a fraction of a beat that runs while the
//! slip mode is engaged: the deck plays the loop, the track keeps running
//! underneath, and the deck continues where the track was when the roll
//! ended.  The tests drive the real engine through `render_block()` and
//! measure what the engine really did:
//!
//!   * the loop of the roll keeps the output continuous and holds the
//!     playhead inside the region;
//!   * the hidden playhead of the slip mode runs over the region while the
//!     roll holds the deck inside it;
//!   * the release of the slip mode snaps the playhead forward to the
//!     hidden playhead, and the deck comes back to the track.
//!
//! The measurements are renders of the DSP chain, not a measurement of an
//! audio device: the criteria that need a device stay pending hardware
//! verification (see the acceptance record).

use std::f32::consts::PI;

use super::helpers::*;

// ---------------------------------------------------------------------------
// The test signal
// ---------------------------------------------------------------------------

/// The frequency of the test tone.
///
/// At 44.1 kHz the period of the tone is exactly 100 frames, so a region
/// of 4400 frames holds 44 whole periods and the wrap of the region
/// carries no phase step.  A wrap that loses samples, that stops the deck
/// or that produces a click shows up in the rendered signal.
const TONE_HZ: f32 = 441.0;

/// The amplitude of the test tone: a quarter of full scale.
const TONE_LEVEL: f32 = 0.25;

/// The region of the roll: 4400 frames, 44 whole periods of the tone.
const ROLL_START: u64 = 0;
const ROLL_FRAMES: u64 = 4_400;
const ROLL_END: u64 = ROLL_START + ROLL_FRAMES;

/// The level the render has to reach for the test to take it for signal.
const SIGNAL_THRESHOLD: f32 = TONE_LEVEL * 0.5;

/// The largest jump of the delivered samples that is not a click.
///
/// The natural step of the tone is 2 * pi * 441 / 44100 * 0.25 = 0.0157;
/// a click at the wrap of the region is far above that.
const CLICK_LIMIT: f32 = 0.05;

/// The tone of the test, as the file holds it.
fn tone(frame: u32) -> f32 {
    let phase = 2.0 * PI * TONE_HZ * frame as f32 / SAMPLE_RATE as f32;

    phase.sin() * TONE_LEVEL
}

/// A deck that plays a constant signal.
///
/// The constant signal is the signal of the existing loop test: the
/// output callback of the open device competes for the material of the
/// deck, so the phase of a tone jumps from one render block to the next.
/// A constant signal shows a dropout and a click of the region, and it
/// does not show the phase.
fn engine_with_constant(name: &str) -> (phairdj_audio::Engine, std::path::PathBuf) {
    let engine = engine();
    let file = test_path(name);
    write_wav(&file, 10 * SAMPLE_RATE, |_| TONE_LEVEL);

    engine.load(0, &file).expect("the deck must load the file");
    engine.set_master_gain(1.0);
    // The crossfader sits on deck A, so only deck A reaches the master.
    engine.set_crossfader(0.0);

    (engine, file)
}

/// A deck that plays the test tone.
fn engine_with_tone(name: &str) -> (phairdj_audio::Engine, std::path::PathBuf) {
    let engine = engine();
    let file = test_path(name);
    write_wav(&file, 10 * SAMPLE_RATE, tone);

    engine.load(0, &file).expect("the deck must load the file");
    engine.set_master_gain(1.0);
    engine.set_crossfader(0.0);

    (engine, file)
}

/// The number of frames the playhead of the deck stands at.
fn position(engine: &phairdj_audio::Engine) -> u64 {
    engine.position(0)
}

// ---------------------------------------------------------------------------
// DECK-004 — the region of the roll
// ---------------------------------------------------------------------------

/// DECK-004 — the region of the roll holds the deck and keeps the output
/// continuous.
///
/// The deck plays a tone of 441 Hz and repeats a region of 4400 frames.
/// The region holds 44 whole periods of the tone, so the wrap carries no
/// phase step.  The playhead has to stay inside the region while the
/// region runs, the render has to carry the signal of the tone, and the
/// wrap must not click.
#[test]
fn the_region_of_the_roll_holds_the_deck_and_keeps_the_output_continuous() {
    let (engine, _file) = engine_with_constant("roll_region.wav");

    // The beat-roll of the studio starts the slip mode first, so that the
    // hidden playhead stands where the deck stands before the region of
    // the roll begins.
    engine
        .set_slip(0, true)
        .expect("the slip mode must be accepted");
    engine
        .set_loop(0, ROLL_START, ROLL_END, true)
        .expect("the region of the roll must be accepted");
    engine.play(0).expect("the deck must start");

    wait_for_signal(&engine, SIGNAL_THRESHOLD);
    // The first blocks carry the jump to the in-point; the measurement
    // starts after them.
    render_blocks(&engine, 4);

    let underruns_before = engine.underrun_count();
    let samples = render_blocks(&engine, 40);
    let underruns_after = engine.underrun_count();

    let delta = max_delta_of_delivered_samples(&samples);
    let silence = longest_silence(&samples);
    let delivered = samples.iter().filter(|s| s.abs() >= 1.0e-9).count();
    let frames = samples.len() as u64 / 2;
    let wraps = frames / ROLL_FRAMES;
    let position = position(&engine);

    println!("DECK-004 — the region of the beat-roll");
    println!(
        "  {} wraps of {} frames, playhead at {} (region {} … {}), \
         largest jump {:.5}, longest silence {} samples, {} % delivered, underruns {}",
        wraps,
        ROLL_FRAMES,
        position,
        ROLL_START,
        ROLL_END,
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
        "the deck must not run dry while the region repeats"
    );
    assert!(
        delivered * 2 > samples.len(),
        "the region must deliver its material, only {} % of the render carried a signal",
        delivered * 100 / samples.len().max(1)
    );
    assert!(
        (ROLL_START..ROLL_END).contains(&position),
        "the playhead must stay inside the region, it is at {position}"
    );
    assert!(
        delta < CLICK_LIMIT,
        "the wrap of the region must not click, the largest jump was {delta}"
    );
}

// ---------------------------------------------------------------------------
// DECK-006 — the hidden playhead of the slip mode
// ---------------------------------------------------------------------------

/// DECK-006 — the hidden playhead of the slip mode runs over the region
/// while the roll holds the deck inside it.
///
/// The slip mode is engaged before the region starts, the way the studio
/// starts a beat-roll.  The playhead of the deck then repeats the region,
/// while the hidden playhead advances with the material and leaves the
/// region behind.  The distance between the two playheads is the part of
/// the track the DJ skipped.
#[test]
fn the_hidden_playhead_runs_over_the_region_of_the_roll() {
    let (engine, _file) = engine_with_constant("roll_slip.wav");

    engine
        .set_slip(0, true)
        .expect("the slip mode must be accepted");
    engine
        .set_loop(0, ROLL_START, ROLL_END, true)
        .expect("the region of the roll must be accepted");
    engine.play(0).expect("the deck must start");

    wait_for_signal(&engine, SIGNAL_THRESHOLD);
    render_blocks(&engine, 4);

    let hidden_before = engine.slip_frame(0);
    let samples = render_blocks(&engine, 40);
    let hidden_after = engine.slip_frame(0);
    let position = position(&engine);

    let advanced = hidden_after.saturating_sub(hidden_before);
    let distance = hidden_after.saturating_sub(position);
    let delivered = samples.iter().filter(|s| s.abs() >= 1.0e-9).count();

    println!("DECK-006 — the hidden playhead of the slip mode");
    println!(
        "  hidden playhead {} → {} ({} frames advanced), playhead of the deck at {}, \
         distance {} frames, {} % delivered",
        hidden_before,
        hidden_after,
        advanced,
        position,
        distance,
        delivered * 100 / samples.len().max(1)
    );

    assert!(
        engine.slip_enabled(0),
        "the slip mode must run while the roll runs"
    );
    assert!(
        advanced > 0,
        "the hidden playhead must advance with the material, it advanced {advanced} frames"
    );
    assert!(
        hidden_after > ROLL_END,
        "the hidden playhead must leave the region behind, it is at {hidden_after}"
    );
    assert!(
        (ROLL_START..ROLL_END).contains(&position),
        "the roll must hold the deck inside the region, the playhead is at {position}"
    );
    assert!(
        distance > 0,
        "the hidden playhead must stand in front of the playhead of the deck, the distance is {distance} frames"
    );
}

// ---------------------------------------------------------------------------
// DECK-006 — the release snaps the playhead forward
// ---------------------------------------------------------------------------

/// DECK-006 — the release of the slip mode snaps the playhead forward to
/// the hidden playhead.
///
/// The roll runs, the hidden playhead runs on, and the release of the slip
/// mode brings the deck back to the track: the playhead jumps forward to
/// the hidden playhead, the region is released, and the deck plays on
/// where the track was.  The render must carry the signal of the tone
/// again after the jump — the deck may not stay silent.
#[test]
fn the_release_of_the_slip_mode_snaps_the_playhead_forward() {
    let (engine, _file) = engine_with_tone("roll_release.wav");

    engine
        .set_slip(0, true)
        .expect("the slip mode must be accepted");
    engine
        .set_loop(0, ROLL_START, ROLL_END, true)
        .expect("the region of the roll must be accepted");
    engine.play(0).expect("the deck must start");

    wait_for_signal(&engine, SIGNAL_THRESHOLD);
    render_blocks(&engine, 8);

    // The roll runs on; the hidden playhead leaves the region behind.
    let hidden = engine.slip_frame(0);
    let position_before = position(&engine);

    // The release of the slip mode: the studio does the same when the
    // beat-roll ends.
    engine
        .set_slip(0, false)
        .expect("the slip mode must be released");
    render_blocks(&engine, 2);

    let position_after = position(&engine);
    let region_after = engine.loop_region(0);

    // The deck has to come back to the track: the render must carry the
    // signal of the tone again.
    let mut recovery_blocks = 0u32;
    let mut recovered = false;
    for _ in 0..64 {
        recovery_blocks += 1;
        if last_block_peak(&engine) >= SIGNAL_THRESHOLD {
            recovered = true;
            break;
        }
    }

    println!("DECK-006 — the release of the slip mode");
    println!(
        "  hidden playhead at {hidden}, playhead {} → {position_after}, \
         region after the release: {}, the signal came back after {recovery_blocks} blocks",
        position_before,
        match region_after {
            Some((start, end)) => format!("{start} … {end}"),
            None => "released".to_string(),
        }
    );

    assert!(
        !engine.slip_enabled(0),
        "the slip mode must be off after the release"
    );
    assert!(
        position_after > ROLL_END,
        "the playhead must stand in front of the region, it is at {position_after}"
    );
    assert!(
        position_after >= hidden,
        "the playhead must land at or behind the hidden playhead {hidden}, it is at {position_after}"
    );
    assert!(
        position_after - position_before > ROLL_FRAMES,
        "the playhead must jump out of the region, it moved from {position_before} to {position_after}"
    );
    assert!(
        region_after.is_none(),
        "the region must be released, the deck continues with the track"
    );
    assert!(
        recovered,
        "the deck must carry the signal of the track again after the release"
    );
}
