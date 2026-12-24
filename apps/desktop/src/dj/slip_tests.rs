// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/slip_tests.rs — the tests of the slip mode and of the beat-roll.
//!
//! They cover the four promises of the two features:
//!
//!   * the slip mode can be switched on and off, and the deck keeps a
//!     hidden playhead while it runs;
//!   * a beat-roll plays a loop of the size of the pad, in the tempo of
//!     the track — or in the fallback tempo when the track has none;
//!   * the end of a beat-roll brings the deck back to the track, and the
//!     slip mode of before the roll comes back with it;
//!   * the slip mode survives the reopening of the audio streams.
//!
//! The tests that need the engine run on the engine of the machine: on a
//! machine without an audio device the engine exists, but it does not
//! play.

use phairdj_core::config::Settings;

use super::*;
use phairdj_core::config::FALLBACK_BPM_DEFAULT;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// A studio without an engine.
///
/// The tests of the state of the studio do not need a sound: they check
/// what the interface believes about the deck.
fn studio() -> DjState {
    DjState::without_engine()
}

/// A studio with the real engine of the machine.
fn studio_with_engine() -> DjState {
    DjState::new()
}

/// Give a deck the state of a track that plays.
///
/// The file does not exist: the tests are about the state of the studio,
/// not about the decoding of a file.
fn fill_deck(state: &mut DjState, deck: u32) {
    let slot = &mut state.decks[deck as usize];

    slot.bpm = 124.0;
    slot.total_frames = 44_100 * 180;
    slot.position_frames = 44_100 * 30;
    slot.playing = true;
}

/// The commands of a studio, in the order they were dispatched.
fn commands(state: &DjState) -> Vec<EngineCommand> {
    state.dispatched().to_vec()
}

/// True when the trace holds a command of the given kind.
fn holds(trace: &[EngineCommand], wanted: &EngineCommand) -> bool {
    trace.iter().any(|command| command == wanted)
}

/// True when the studio talks to a running engine.
///
/// A machine without an audio device has no engine: the tests that read
/// the trace of the session only say something on a machine with sound.
fn engine_runs(state: &DjState) -> bool {
    state.status().is_ready()
}

// ---------------------------------------------------------------------------
// The slip mode
// ---------------------------------------------------------------------------

#[test]
fn the_slip_mode_of_a_deck_can_be_switched() {
    let mut state = studio();

    state.toggle_slip(DECK_A);
    assert!(state.deck(DECK_A).slip_enabled);

    state.toggle_slip(DECK_A);
    assert!(!state.deck(DECK_A).slip_enabled);
}

#[test]
fn the_slip_mode_leaves_the_other_deck_alone() {
    let mut state = studio();

    state.toggle_slip(DECK_A);

    assert!(state.deck(DECK_A).slip_enabled);
    assert!(!state.deck(DECK_B).slip_enabled);
}

#[test]
fn the_hidden_playhead_starts_where_the_deck_stands() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    state.toggle_slip(DECK_A);

    assert_eq!(state.deck(DECK_A).slip_frame, 44_100 * 30);
}

#[test]
fn the_slip_mode_is_sent_to_the_engine() {
    let mut state = studio_with_engine();

    state.toggle_slip(DECK_A);

    if !engine_runs(&state) {
        // Without an engine there is nothing to ask; the state of the
        // deck is covered by the other tests.
        return;
    }

    let trace = commands(&state);
    assert!(
        holds(
            &trace,
            &EngineCommand::SetSlip {
                deck: DECK_A,
                enabled: true
            }
        ),
        "the engine was asked for the slip mode: {trace:?}"
    );
}

// ---------------------------------------------------------------------------
// The beat-roll
// ---------------------------------------------------------------------------

#[test]
fn a_beat_roll_plays_a_loop_of_the_size_of_the_pad() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    state.toggle_beat_roll(DECK_A, 1.0);

    assert_eq!(state.deck(DECK_A).beat_roll_beats, Some(1.0));
    assert!(state.deck(DECK_A).slip_enabled);
    assert!(state.deck(DECK_A).loop_enabled);
}

#[test]
fn the_loop_of_a_beat_roll_is_as_long_as_its_beats() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    // 124 BPM: a beat is 60 / 124 seconds, a half beat half of it.
    let (start, end) = state.beat_roll_region(DECK_A, 0.5);
    let half_beat = (0.5 * 60.0 / 124.0 * 44_100.0) as u64;

    assert_eq!(start, 44_100 * 30);
    assert_eq!(end - start, half_beat);
}

#[test]
fn a_beat_roll_without_a_known_tempo_falls_back_to_the_default_tempo() {
    let mut state = studio();
    let slot = &mut state.decks[DECK_A as usize];
    slot.bpm = 0.0;
    slot.total_frames = 44_100 * 180;
    slot.position_frames = 44_100 * 30;

    state.toggle_beat_roll(DECK_A, 1.0);

    let (start, end) = state.beat_roll_region(DECK_A, 1.0);
    let beat = (60.0 / FALLBACK_BPM_DEFAULT * 44_100.0) as u64;

    assert_eq!(end - start, beat);
    assert!(
        state
            .last_notice()
            .is_some_and(|notice| notice.contains("120 BPM")),
        "the studio says that it uses the fallback tempo: {:?}",
        state.last_notice()
    );
}

#[test]
fn the_fallback_tempo_of_the_settings_drives_the_beat_roll() {
    let mut state = studio();
    let slot = &mut state.decks[DECK_A as usize];
    slot.bpm = 0.0;
    slot.total_frames = 44_100 * 180;
    slot.position_frames = 44_100 * 30;

    state.set_fallback_bpm(90.0);
    assert_eq!(state.fallback_bpm(), 90.0);

    state.toggle_beat_roll(DECK_A, 1.0);

    let (start, end) = state.beat_roll_region(DECK_A, 1.0);
    let beat = (60.0 / 90.0 * 44_100.0) as u64;

    assert_eq!(end - start, beat);
    assert!(
        state
            .last_notice()
            .is_some_and(|notice| notice.contains("90 BPM")),
        "the studio says which tempo it uses: {:?}",
        state.last_notice()
    );
}

#[test]
fn a_fallback_tempo_outside_the_range_is_brought_into_it() {
    let mut state = studio();

    state.set_fallback_bpm(10.0);
    assert_eq!(state.fallback_bpm(), 40.0);

    state.set_fallback_bpm(400.0);
    assert_eq!(state.fallback_bpm(), 240.0);

    state.set_fallback_bpm(f32::NAN);
    assert_eq!(state.fallback_bpm(), FALLBACK_BPM_DEFAULT);
}

#[test]
fn the_fallback_tempo_of_the_settings_reaches_the_studio() {
    // The settings of the user decide the tempo; the studio takes it
    // over when the application hands the settings over.
    let mut settings = Settings::default();
    settings.audio.default_fallback_bpm = 128.0;

    let mut state = studio();
    state.set_fallback_bpm(settings.audio.fallback_bpm());

    assert_eq!(state.fallback_bpm(), 128.0);
}

#[test]
fn a_beat_roll_of_a_size_the_studio_does_not_know_is_refused() {
    let mut state = studio();

    state.toggle_beat_roll(DECK_A, 3.0);

    assert_eq!(state.deck(DECK_A).beat_roll_beats, None);
    assert!(
        state
            .last_error()
            .is_some_and(|error| error.contains("3 beats")),
        "the studio names the size it refused: {:?}",
        state.last_error()
    );
}

#[test]
fn a_second_pad_moves_the_beat_roll_to_the_other_size() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    state.toggle_beat_roll(DECK_A, 1.0);
    state.toggle_beat_roll(DECK_A, 2.0);

    assert_eq!(state.deck(DECK_A).beat_roll_beats, Some(2.0));
    assert!(state.deck(DECK_A).slip_enabled);
}

#[test]
fn the_slip_mode_cannot_be_released_while_a_beat_roll_runs() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    state.toggle_beat_roll(DECK_A, 1.0);
    state.toggle_slip(DECK_A);

    assert!(
        state.deck(DECK_A).slip_enabled,
        "the slip mode of the roll stays engaged"
    );
    assert!(
        state
            .last_notice()
            .is_some_and(|notice| notice.contains("beat-roll")),
        "the studio says why the button did nothing: {:?}",
        state.last_notice()
    );
}

#[test]
fn a_new_track_has_no_hidden_playhead() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    state.toggle_slip(DECK_A);
    assert!(state.deck(DECK_A).slip_enabled);

    state.release_slip(DECK_A);

    assert!(!state.deck(DECK_A).slip_enabled);
    assert_eq!(state.deck(DECK_A).slip_frame, 0);
}

// ---------------------------------------------------------------------------
// The end of a beat-roll
// ---------------------------------------------------------------------------

#[test]
fn the_end_of_a_beat_roll_brings_the_deck_back_to_the_track() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    state.toggle_beat_roll(DECK_A, 1.0);

    // The hidden playhead moved on while the roll was running.
    let slot = &mut state.decks[DECK_A as usize];
    slot.slip_frame = 44_100 * 31;

    state.toggle_beat_roll(DECK_A, 1.0);

    assert_eq!(state.deck(DECK_A).beat_roll_beats, None);
    assert!(!state.deck(DECK_A).loop_enabled);
    assert_eq!(state.deck(DECK_A).position_frames, 44_100 * 31);
}

#[test]
fn the_end_of_a_beat_roll_releases_the_slip_mode_of_before() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    state.toggle_beat_roll(DECK_A, 1.0);
    state.toggle_beat_roll(DECK_A, 1.0);

    assert!(!state.deck(DECK_A).slip_enabled);
    assert!(!state.deck(DECK_A).slip_before_roll);
}

#[test]
fn a_deck_that_ran_in_the_slip_mode_keeps_it_after_the_beat_roll() {
    let mut state = studio();
    fill_deck(&mut state, DECK_A);

    state.toggle_slip(DECK_A);
    state.toggle_beat_roll(DECK_A, 1.0);

    assert!(state.deck(DECK_A).slip_before_roll);

    state.toggle_beat_roll(DECK_A, 1.0);

    assert_eq!(state.deck(DECK_A).beat_roll_beats, None);
    assert!(state.deck(DECK_A).slip_enabled);
    assert!(!state.deck(DECK_A).slip_before_roll);
}

#[test]
fn the_end_of_a_beat_roll_takes_the_loop_away_from_the_engine() {
    let mut state = studio_with_engine();
    fill_deck(&mut state, DECK_A);

    state.toggle_beat_roll(DECK_A, 1.0);
    state.toggle_beat_roll(DECK_A, 1.0);

    if !engine_runs(&state) {
        return;
    }

    let trace = commands(&state);
    assert!(
        holds(&trace, &EngineCommand::ClearLoop { deck: DECK_A }),
        "the engine was asked to take the loop away: {trace:?}"
    );
}

// ---------------------------------------------------------------------------
// The reopening of the audio streams
// ---------------------------------------------------------------------------

#[test]
fn the_slip_mode_survives_the_reopening_of_the_audio() {
    let mut state = studio_with_engine();

    state.toggle_slip(DECK_A);
    assert!(state.deck(DECK_A).slip_enabled);

    let outcome = state.reopen_audio(&Settings::default());

    assert!(
        state.deck(DECK_A).slip_enabled,
        "the deck still runs in the slip mode after the reopening"
    );

    if !outcome.engine_ready {
        return;
    }

    let trace = commands(&state);
    assert!(
        holds(
            &trace,
            &EngineCommand::SetSlip {
                deck: DECK_A,
                enabled: true
            }
        ),
        "the new engine was asked for the slip mode: {trace:?}"
    );
}

#[test]
fn a_running_beat_roll_survives_the_reopening_of_the_audio() {
    let mut state = studio_with_engine();
    fill_deck(&mut state, DECK_A);

    state.toggle_beat_roll(DECK_A, 1.0);

    let outcome = state.reopen_audio(&Settings::default());

    assert_eq!(state.deck(DECK_A).beat_roll_beats, Some(1.0));
    assert!(state.deck(DECK_A).slip_enabled);

    if !outcome.engine_ready {
        return;
    }

    let trace = commands(&state);
    assert!(
        trace.iter().any(|command| matches!(
            command,
            EngineCommand::SetLoop {
                deck: DECK_A,
                enabled: true,
                ..
            }
        )),
        "the new engine got the loop of the roll: {trace:?}"
    );
}
