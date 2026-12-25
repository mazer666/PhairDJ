// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dsp_acceptance/main.rs — The offline render-and-analyse acceptance suite
//! of the audio engine.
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
//!
//! The suite is split over several files, so that every file stays short
//! (`CODE-001`): this file holds the tests of the mixer, `helpers.rs` the
//! shared measurements, `crossfader_blend.rs` the blend of two decks,
//! `loop_region.rs` the test of the loop region, `priming.rs` the
//! deterministic priming, `slip_and_roll.rs` and
//! `stereo_metering.rs` the tests of the slip and the metering and
//! `split_cue.rs` the test of the split cue of the headphones.

mod crossfader_blend;
mod helpers;
mod loop_region;
mod priming;
mod slip_and_roll;
mod split_cue;
mod stereo_metering;

use std::time::Duration;

use phairdj_audio::{CrossfaderCurve, EqBand};

use helpers::*;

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
    fn apply(&self, engine: &phairdj_audio::Engine) {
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
///
/// The pre-roll in front of both levels is `RAMP_SETTLE_BLOCKS` blocks long.
/// That is longer than the longest smoothing ramp of the suite (100 ms), so
/// both levels are settled levels: a level that was still moving would make
/// the step smaller than it is and the share of it too large.
fn measure_ramp(
    engine: &phairdj_audio::Engine,
    before: Ramp,
    after: Ramp,
    smoothing_ms: f32,
) -> RampResult {
    let settle = priming::settle_blocks(smoothing_ms);

    for _attempt in 0..8 {
        // Every measurement starts from the same state, so the levels of the
        // cases can be compared with each other.
        engine.set_fader(0, 1.0);
        engine.set_trim(0, 1.0).expect("the trim must be accepted");
        engine
            .set_eq(0, EqBand::Low, 1.0)
            .expect("the equaliser must accept the value");

        before.apply(engine);
        let level_before = priming::settled_peak(engine, &[0], settle);

        // Render one contiguous block so a concurrent PortAudio callback cannot
        // advance the ramp between separate render_block() calls.
        after.apply(engine);
        if let Some(window) = priming::render_window(engine, &[0], 4096) {
            pace_render(Duration::from_millis(93));
            let level_after = priming::settled_peak(engine, &[0], settle);
            return RampResult {
                level_before,
                level_after,
                hard_step: (level_after - level_before).abs(),
                measured_delta: max_sample_delta(&window),
            };
        }
    }
    panic!("deck 0 did not deliver a contiguous 4096-frame ramp window within 8 attempts");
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
        let result = measure_ramp(&engine, before, after, 10.0);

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
    let long = measure_ramp(&engine, Ramp::Fader(0.0), Ramp::Fader(1.0), 100.0);
    engine
        .set_smoothing_ms(10.0)
        .expect("the smoothing time must be accepted");
    let short = measure_ramp(&engine, Ramp::Fader(0.0), Ramp::Fader(1.0), 10.0);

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
    // enough for the release to finish with guaranteed deck delivery.
    let _ = priming::render_full_blocks(&engine, &[0, 1], 30);
    let quiet_peak = priming::settled_peak(&engine, &[0, 1], 1);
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
