// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/readback_tests.rs — the tests of the read-back of the engine.
//!
//! The engine owns a part of the truth of the studio.  The tick of the
//! studio reads that truth in one pass and applies it in one place, so
//! that the interface never shows a playhead of one moment next to a
//! level of another moment.
//!
//! The tests hand over snapshots that were written by hand: the behaviour
//! of the studio can be checked without an audio device, and the logic of
//! the pass is not written twice.

use phairdj_audio::StereoLevels;

use super::readback::{DeckTelemetry, EngineSnapshot};
use super::*;

/// The sample rate the tests of the read-back use.
const RATE: u32 = 44_100;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// The truth of an engine that runs.
fn running() -> EngineSnapshot {
    let mut snapshot = EngineSnapshot::absent();

    snapshot.engine_present = true;
    snapshot.engine_running = true;
    snapshot.sample_rate = RATE;

    snapshot
}

/// The truth of one deck of the snapshot.
fn deck(
    position_frames: u64,
    playing: bool,
    levels: StereoLevels,
    loop_region: Option<(u64, u64)>,
    slip_enabled: bool,
    slip_frame: u64,
) -> DeckTelemetry {
    DeckTelemetry {
        position_frames,
        playing,
        levels,
        loop_region,
        slip_enabled,
        slip_frame,
    }
}

// ---------------------------------------------------------------------------
// The decks
// ---------------------------------------------------------------------------

#[test]
fn the_read_back_applies_the_playhead_and_the_transport_of_the_deck() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        44_100 * 12,
        true,
        StereoLevels { left: 0.4, right: 0.2 },
        None,
        false,
        0,
    );

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.deck(DECK_A).position_frames, 44_100 * 12);
    assert!(state.deck(DECK_A).playing);
    assert_eq!(
        state.deck(DECK_A).levels,
        StereoLevels { left: 0.4, right: 0.2 }
    );
}

#[test]
fn the_decks_keep_their_own_truth() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(1_000, true, StereoLevels::SILENT, None, false, 0);
    snapshot.decks[1] = deck(2_000, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(state.deck(DECK_A).position_frames, 1_000);
    assert!(state.deck(DECK_A).playing);
    assert_eq!(state.deck(DECK_B).position_frames, 2_000);
    assert!(!state.deck(DECK_B).playing);
}

#[test]
fn a_loop_that_the_engine_holds_runs_on_the_deck() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        0,
        false,
        StereoLevels::SILENT,
        Some((44_100, 88_200)),
        false,
        0,
    );

    state.sync_from_engine_snapshot(&snapshot);

    assert!(state.deck(DECK_A).loop_enabled);
    assert_eq!(state.deck(DECK_A).loop_region, Some((44_100, 88_200)));
    assert_eq!(state.deck(DECK_B).loop_region, None);
    assert!(!state.deck(DECK_B).loop_enabled);
}

#[test]
fn a_loop_that_the_engine_dropped_is_gone_from_the_deck() {
    let mut state = headless();

    state.deck_mut(DECK_A).unwrap().loop_enabled = true;
    state.deck_mut(DECK_A).unwrap().loop_region = Some((44_100, 88_200));
    state.deck_mut(DECK_A).unwrap().beat_roll_beats = Some(1.0);

    let mut snapshot = running();
    snapshot.decks[0] = deck(0, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert!(!state.deck(DECK_A).loop_enabled);
    assert_eq!(state.deck(DECK_A).loop_region, None);
    assert_eq!(
        state.deck(DECK_A).beat_roll_beats, None,
        "a beat-roll runs on a loop of the engine"
    );
}

// ---------------------------------------------------------------------------
// The slip mode
// ---------------------------------------------------------------------------

#[test]
fn the_hidden_playhead_follows_the_engine_while_the_slip_mode_runs() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.decks[0] = deck(
        44_100,
        true,
        StereoLevels::SILENT,
        None,
        true,
        44_100 * 31,
    );

    state.sync_from_engine_snapshot(&snapshot);

    assert!(state.deck(DECK_A).slip_enabled);
    assert_eq!(state.deck(DECK_A).slip_frame, 44_100 * 31);
}

#[test]
fn the_slip_mode_of_the_deck_follows_the_engine() {
    let mut state = headless();
    let mut snapshot = running();

    state.deck_mut(DECK_A).unwrap().slip_enabled = true;

    snapshot.decks[0] = deck(0, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert!(
        !state.deck(DECK_A).slip_enabled,
        "the engine is the one that knows whether the slip mode runs"
    );
}

#[test]
fn a_deck_without_the_slip_mode_keeps_the_playhead_of_its_last_roll() {
    let mut state = headless();
    let mut snapshot = running();

    state.deck_mut(DECK_A).unwrap().slip_frame = 44_100 * 31;

    snapshot.decks[0] = deck(0, false, StereoLevels::SILENT, None, false, 0);

    state.sync_from_engine_snapshot(&snapshot);

    assert_eq!(
        state.deck(DECK_A).slip_frame,
        44_100 * 31,
        "the hidden playhead of a roll that is over stays readable"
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
