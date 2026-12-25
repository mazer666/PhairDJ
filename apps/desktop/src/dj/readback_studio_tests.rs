// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/readback_studio_tests.rs — the tests of the read-back of the studio.
//!
//! The engine owns more than the decks: the level meters and their
//! latches, the pads of the performance sampler, the recorder of the
//! master mix and the counter of the underruns.  The tests hand over
//! snapshots that were written by hand, so that the behaviour of the
//! studio can be checked without an audio device.
//!
//! The tests of the decks live in `readback_tests`.

use phairdj_audio::{CrossfaderCurve, Engine, EngineConfig, StereoLevels};

use super::readback::DeckTelemetry;
use super::readback_support::{deck, headless, running, RATE};
use super::*;

// ---------------------------------------------------------------------------
// The mixer
// ---------------------------------------------------------------------------

#[test]
fn the_curve_of_the_crossfader_is_read_from_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.crossfader_curve = Some(CrossfaderCurve::ScratchCut);

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(
        state.mixer().crossfader_curve,
        CrossfaderCurve::ScratchCut,
        "the studio shows the curve the engine really plays with"
    );
    assert_eq!(state.crossfader_curve(), CrossfaderCurve::ScratchCut);
}

#[test]
fn a_studio_without_a_curve_keeps_the_curve_it_holds() {
    let mut state = headless();
    let mut snapshot = running();

    state.set_crossfader_curve(CrossfaderCurve::Linear);
    snapshot.crossfader_curve = None;

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(
        state.mixer().crossfader_curve,
        CrossfaderCurve::Linear,
        "there is no curve to read back: the studio invents nothing"
    );
}

#[test]
fn the_curve_follows_the_engine_that_is_driven_directly() {
    // The engine needs an audio device.  On a machine without one the
    // studio must still start; the check below then proves that the
    // degradation is graceful.
    let Ok(engine) = Engine::new(EngineConfig::default()) else {
        let state = headless();
        assert!(!state.is_ready());
        return;
    };

    let engine = Arc::new(engine);

    // The curve is set on the engine itself, without the studio in
    // between: the studio has to read it back.
    engine
        .set_crossfader_curve(CrossfaderCurve::ScratchCut)
        .expect("the crossfader must accept the curve");

    let mut state = headless();
    state.engine = Some(engine);
    state.sync_from_engine();

    assert_eq!(
        state.mixer().crossfader_curve,
        CrossfaderCurve::ScratchCut,
        "the curve of the engine is the curve of the mixer"
    );
}

// ---------------------------------------------------------------------------
// The meter
// ---------------------------------------------------------------------------

#[test]
fn the_clip_latch_counts_the_clips_of_the_master() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.master_levels = StereoLevels { left: 1.05, right: 0.2 };

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.master_clip_events(0), 1);
    assert_eq!(state.master_clip_events(1), 0);
    assert!(state.master_clip_latch_remaining(0) > 0.0);
}

#[test]
fn the_clip_latch_of_a_deck_counts_its_own_clips() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[1] = deck(
        0,
        true,
        StereoLevels { left: 1.05, right: 0.1 },
        None,
        false,
        0,
    );

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.deck_clip_events(1)[0], 1);
    assert_eq!(state.deck_clip_events(1)[1], 0);
    assert_eq!(state.deck_clip_events(0)[0], 0);
}

// ---------------------------------------------------------------------------
// The sampler, the recorder and the underruns
// ---------------------------------------------------------------------------

#[test]
fn the_pads_of_the_sampler_follow_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.sample_playing[1] = true;

    state.sync_from_engine_snapshot(&snapshot);

    assert!(state.sampler().pads[1].playing);
    assert!(!state.sampler().pads[0].playing);
}

#[test]
fn the_timer_of_the_recording_counts_the_frames_of_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.recording_active = true;
    snapshot.recorded_frames = u64::from(RATE) * 3;

    state.sync_from_engine_snapshot(&snapshot);

    assert!(state.recording().active);
    assert_eq!(state.recording().elapsed_seconds, 3);
}

#[test]
fn the_underruns_of_the_engine_are_read() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.underruns = 7;

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.underruns, 7);
}

// ---------------------------------------------------------------------------
// The edge cases
// ---------------------------------------------------------------------------

#[test]
fn a_studio_without_an_engine_keeps_the_state_it_holds() {
    let mut state = headless();

    state.deck_mut(DECK_A).unwrap().loop_enabled = true;
    state.deck_mut(DECK_A).unwrap().loop_region = Some((44_100, 88_200));
    state.deck_mut(DECK_A).unwrap().position_frames = 44_100;

    state.sync_from_engine_snapshot(&EngineSnapshot::absent());

    assert_eq!(state.deck(DECK_A).loop_region, Some((44_100, 88_200)));
    assert!(state.deck(DECK_A).loop_enabled);
    assert_eq!(
        state.deck(DECK_A).position_frames,
        44_100,
        "there is nothing to read back: the studio invents nothing"
    );
}

#[test]
fn a_studio_without_an_engine_keeps_the_mixer_strip_it_holds() {
    let mut state = headless();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.eq_low = 1.5;
        deck.fader = 0.4;
        deck.filter = -0.5;
    }
    state.mixer.crossfader = 0.75;

    state.sync_from_engine_snapshot(&EngineSnapshot::absent());

    assert_eq!(state.deck(DECK_A).eq_low, 1.5);
    assert_eq!(state.deck(DECK_A).fader, 0.4);
    assert_eq!(state.deck(DECK_A).filter, -0.5);
    assert_eq!(state.mixer().crossfader, 0.75);
    assert_eq!(
        state.deck(DECK_A).filter_cutoff_hz, None,
        "without an engine there is no corner frequency to show"
    );
}

#[test]
fn the_master_falls_back_to_silence_without_an_engine() {
    let mut state = headless();

    state.mixer.master_levels = StereoLevels { left: 0.8, right: 0.8 };

    state.sync_from_engine_snapshot(&EngineSnapshot::absent());

    assert_eq!(state.mixer().master_levels, StereoLevels::SILENT);
    assert!(
        !state.sampler().pads[0].playing,
        "nothing sounds without an engine"
    );
}

#[test]
fn a_stopped_engine_shows_stopped_decks() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.engine_running = false;
    snapshot.decks[0] = deck(0, false, StereoLevels::SILENT, None, false, 0);
    snapshot.master_levels = StereoLevels::SILENT;

    state.deck_mut(DECK_A).unwrap().playing = true;
    state.deck_mut(DECK_A).unwrap().position_frames = 44_100 * 5;

    state.sync_from_engine_snapshot(&snapshot);

    assert!(!state.deck(DECK_A).playing);
    assert_eq!(state.deck(DECK_A).position_frames, 0);
    assert_eq!(state.deck(DECK_A).levels, StereoLevels::SILENT);
}

#[test]
fn the_bend_and_the_brake_of_the_platter_are_read_from_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = DeckTelemetry {
        jog_bend: 1.2,
        vinyl_braking: true,
        ..DeckTelemetry::SILENT
    };

    state.sync_from_engine_snapshot(&snapshot);

    assert!((state.deck(DECK_A).jog_bend - 1.2).abs() < 1e-5);
    assert!(state.deck(DECK_A).vinyl_braking);
}

#[test]
fn a_deck_without_a_bend_plays_at_the_normal_speed() {
    let mut state = headless();
    let snapshot = running();

    state.sync_from_engine_snapshot(&snapshot);

    assert!((state.deck(DECK_A).jog_bend - 1.0).abs() < 1e-5);
    assert!(!state.deck(DECK_A).vinyl_braking);
}
