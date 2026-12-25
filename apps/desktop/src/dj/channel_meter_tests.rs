// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the meters of the channel strips of the studio.
//!
//! Every channel of the studio has a clip latch of its own: a peak of a
//! deck that reaches the full scale is counted once per passage over
//! full scale, stays visible for the time the user configured and can
//! be acknowledged with a click.  The tests cover the counting, the
//! fall of the latch and the reset.
//!
//! The left and the right channel of a deck count their clips apart: a
//! clip in the left channel never latches the right side of the badge
//! and never reaches the other deck.  The tests cover that symmetry and
//! the reset that clears both sides of a deck at once.
//!
//! Every channel holds a peak of its own as well: the held peak of a
//! deck follows the level of that deck, falls slowly when the level
//! falls below it and uses the time of the peak hold from the settings
//! of the user.  The left and the right channel of a deck hold their
//! peak apart, so the marker of one of them never stands for the other
//! one.  The tests cover the hold of the two channels apart, the fall
//! of the peak and the settings the hold works with.

use phairdj_audio::StereoLevels;
use phairdj_core::config::MeterSettings;

use super::*;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// A studio whose deck A reads the given peak.
fn with_deck_a_levels(left: f32, right: f32) -> DjState {
    let mut state = headless();

    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels { left, right };
    }

    state
}

/// A studio whose deck reads the given levels.
fn with_deck_levels(index: u32, left: f32, right: f32) -> DjState {
    let mut state = headless();

    if let Some(deck) = state.deck_mut(index) {
        deck.levels = StereoLevels { left, right };
    }

    state
}

/// The settings of the meter, as they are shipped.
fn meter() -> MeterSettings {
    MeterSettings::default()
}

#[test]
fn a_clip_of_a_channel_latches_the_badge_of_the_strip() {
    let mut state = with_deck_a_levels(1.05, 0.2);

    state.refresh_channel_clip_latch();

    assert!(state.deck_clip_latch_remaining(0)[0] > 0.0);
    assert_eq!(state.deck_clip_events(0), [1, 0]);
}

#[test]
fn a_quiet_channel_latches_nothing() {
    let mut state = with_deck_a_levels(0.5, 0.2);

    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_latch_remaining(0), [0.0, 0.0]);
    assert_eq!(state.deck_clip_events(0), [0, 0]);
}

#[test]
fn a_clip_that_lasts_is_counted_once() {
    let mut state = with_deck_a_levels(1.05, 1.05);

    // Ten ticks of a clipping channel are one clip, not ten.
    for _ in 0..10 {
        state.refresh_channel_clip_latch();
    }

    assert_eq!(state.deck_clip_events(0), [1, 1]);
    assert_eq!(state.deck_clip_latch_remaining(0), [10.0, 10.0]);
}

#[test]
fn a_second_clip_is_counted_when_the_channel_was_quiet_in_between() {
    let mut state = with_deck_a_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    // The channel is quiet again: the latch falls.
    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 0.2,
            right: 0.2,
        };
    }
    state.refresh_channel_clip_latch();

    // A second passage over full scale is a second clip.
    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 1.05,
            right: 1.05,
        };
    }
    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_events(0), [2, 2]);
}

#[test]
fn the_latch_of_a_clip_falls_when_the_channel_is_quiet() {
    let mut state = with_deck_a_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 0.2,
            right: 0.2,
        };
    }
    state.refresh_channel_clip_latch();

    assert!(state.deck_clip_latch_remaining(0)[0] < 10.0);
    assert!(state.deck_clip_latch_remaining(0)[0] > 9.0);
}

#[test]
fn the_latch_of_a_clip_falls_to_zero() {
    let mut state = with_deck_a_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 0.2,
            right: 0.2,
        };
    }
    for _ in 0..400 {
        state.refresh_channel_clip_latch();
    }

    assert_eq!(state.deck_clip_latch_remaining(0), [0.0, 0.0]);
    assert_eq!(state.deck_clip_events(0), [1, 1]);
}

#[test]
fn a_click_on_the_badge_resets_the_latch_and_the_counter() {
    let mut state = with_deck_a_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    state.reset_deck_clip_latch(0);

    assert_eq!(state.deck_clip_latch_remaining(0), [0.0, 0.0]);
    assert_eq!(state.deck_clip_events(0), [0, 0]);
}

#[test]
fn the_two_decks_keep_a_latch_of_their_own() {
    let mut state = headless();

    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 1.05,
            right: 1.05,
        };
    }
    if let Some(deck) = state.deck_mut(1) {
        deck.levels = StereoLevels {
            left: 0.2,
            right: 0.2,
        };
    }

    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_events(0), [1, 1]);
    assert_eq!(state.deck_clip_events(1), [0, 0]);
}

#[test]
fn a_reset_of_one_deck_leaves_the_other_one_alone() {
    let mut state = headless();

    for index in 0..2 {
        if let Some(deck) = state.deck_mut(index) {
            deck.levels = StereoLevels {
                left: 1.05,
                right: 1.05,
            };
        }
    }
    state.refresh_channel_clip_latch();

    state.reset_deck_clip_latch(0);

    assert_eq!(state.deck_clip_events(0), [0, 0]);
    assert_eq!(state.deck_clip_events(1), [1, 1]);
}

#[test]
fn a_reset_of_a_deck_that_does_not_exist_is_ignored() {
    let mut state = with_deck_a_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    state.reset_deck_clip_latch(7);

    assert_eq!(state.deck_clip_events(0), [1, 1]);
}

#[test]
fn the_time_of_the_latch_comes_from_the_settings_of_the_user() {
    let mut state = with_deck_a_levels(1.05, 1.05);

    let mut settings = meter();
    settings.clip_latch_seconds = 20.0;
    state.set_meter_settings(settings);

    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_latch_remaining(0), [20.0, 20.0]);
}

// ---------------------------------------------------------------------------
// The left and the right channel of a deck count their clips apart
// ---------------------------------------------------------------------------

#[test]
fn a_clip_of_the_left_channel_latches_the_left_side_only() {
    let mut state = with_deck_a_levels(1.05, 0.2);

    state.refresh_channel_clip_latch();

    // The right channel never reached the full scale: it keeps no latch
    // and counts no clip.
    assert_eq!(state.deck_clip_events(0), [1, 0]);
    assert!(state.deck_clip_latch_remaining(0)[0] > 0.0);
    assert_eq!(state.deck_clip_latch_remaining(0)[1], 0.0);
}

#[test]
fn a_clip_of_the_right_channel_latches_the_right_side_only() {
    let mut state = with_deck_a_levels(0.2, 1.05);

    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_events(0), [0, 1]);
    assert_eq!(state.deck_clip_latch_remaining(0)[0], 0.0);
    assert!(state.deck_clip_latch_remaining(0)[1] > 0.0);
}

#[test]
fn a_clip_of_the_left_channel_does_not_reach_the_right_channel() {
    let mut state = with_deck_a_levels(1.05, 0.2);
    state.refresh_channel_clip_latch();

    // The right channel stays quiet: its latch falls while the left one
    // is held.
    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 1.05,
            right: 0.2,
        };
    }
    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_events(0), [1, 0]);
    assert!(state.deck_clip_latch_remaining(0)[0] > 9.0);
    assert_eq!(state.deck_clip_latch_remaining(0)[1], 0.0);
}

#[test]
fn a_clip_of_the_left_channel_of_a_deck_does_not_reach_the_other_deck() {
    let mut state = headless();

    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 1.05,
            right: 0.2,
        };
    }
    if let Some(deck) = state.deck_mut(1) {
        deck.levels = StereoLevels {
            left: 0.2,
            right: 0.2,
        };
    }

    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_events(0), [1, 0]);
    assert_eq!(state.deck_clip_events(1), [0, 0]);
    assert_eq!(state.deck_clip_latch_remaining(1), [0.0, 0.0]);
}

#[test]
fn a_reset_clears_both_sides_of_the_deck() {
    let mut state = with_deck_a_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    state.reset_deck_clip_latch(0);

    assert_eq!(state.deck_clip_latch_remaining(0), [0.0, 0.0]);
    assert_eq!(state.deck_clip_events(0), [0, 0]);
}

#[test]
fn a_reset_clears_only_the_sides_that_clipped() {
    let mut state = with_deck_a_levels(1.05, 0.2);
    state.refresh_channel_clip_latch();

    state.reset_deck_clip_latch(0);

    // The right channel never clipped, and after the reset it still
    // counts nothing.
    assert_eq!(state.deck_clip_events(0), [0, 0]);
    assert_eq!(state.deck_clip_latch_remaining(0)[1], 0.0);
}

#[test]
fn the_two_channels_of_a_deck_count_a_clip_apart() {
    let mut state = headless();

    // The left channel clips twice, the right channel once.
    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 1.05,
            right: 1.05,
        };
    }
    state.refresh_channel_clip_latch();

    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 0.2,
            right: 1.05,
        };
    }
    state.refresh_channel_clip_latch();

    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 1.05,
            right: 1.05,
        };
    }
    state.refresh_channel_clip_latch();

    // The quiet left channel in between separated the two clips of the
    // left side; the right channel never was quiet, so it holds one.
    assert_eq!(state.deck_clip_events(0), [2, 1]);
}

/// The levels a deck falls back to.
fn quiet(state: &mut DjState, index: u32) {
    if let Some(deck) = state.deck_mut(index) {
        deck.levels = StereoLevels {
            left: 0.1,
            right: 0.1,
        };
    }
}

// ---------------------------------------------------------------------------
// The peak hold of the channels
// ---------------------------------------------------------------------------

#[test]
fn a_channel_holds_the_peak_of_its_own_deck() {
    let mut state = with_deck_levels(0, 0.8, 0.2);

    state.refresh_channel_peak_hold();

    assert_eq!(state.mixer().channel_peak_hold[0][0], 0.8);
    assert_eq!(state.mixer().channel_peak_hold_age[0][0], 0.0);
}

#[test]
fn the_two_channels_hold_their_peaks_apart() {
    let mut state = with_deck_levels(0, 0.8, 0.2);
    if let Some(deck) = state.deck_mut(1) {
        deck.levels = StereoLevels {
            left: 0.5,
            right: 0.1,
        };
    }

    state.refresh_channel_peak_hold();

    assert_eq!(state.mixer().channel_peak_hold[0][0], 0.8);
    assert_eq!(state.mixer().channel_peak_hold[1][0], 0.5);
}

#[test]
fn the_left_and_the_right_channel_hold_their_own_peak() {
    let mut state = with_deck_levels(0, 0.8, 0.2);

    state.refresh_channel_peak_hold();

    // The two channels of the deck hold their peak apart: the peak of
    // the left channel never stands for the right one.
    assert_eq!(state.mixer().channel_peak_hold[0][0], 0.8);
    assert_eq!(state.mixer().channel_peak_hold[0][1], 0.2);
}

#[test]
fn a_quiet_channel_lets_only_its_own_peak_fall() {
    let mut state = with_deck_levels(0, 0.8, 0.2);
    state.refresh_channel_peak_hold();

    // The left channel falls silent, the right one keeps its level.
    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 0.1,
            right: 0.2,
        };
    }

    for _ in 0..200 {
        state.refresh_channel_peak_hold();
    }

    // The peak of the left channel fell; the one of the right channel
    // stands, because its own channel is still as loud as the peak.
    assert!(
        state.mixer().channel_peak_hold[0][0] < 0.8,
        "the peak of the left channel did not fall: {}",
        state.mixer().channel_peak_hold[0][0]
    );
    assert_eq!(state.mixer().channel_peak_hold[0][1], 0.2);
}

#[test]
fn a_channel_keeps_its_peak_when_the_signal_falls() {
    let mut state = with_deck_levels(0, 0.8, 0.8);
    state.refresh_channel_peak_hold();

    quiet(&mut state, 0);
    state.refresh_channel_peak_hold();

    assert_eq!(state.mixer().channel_peak_hold[0][0], 0.8);
    assert!(state.mixer().channel_peak_hold_age[0][0] > 0.0);
}

#[test]
fn a_channel_lets_its_peak_fall_again() {
    let mut state = with_deck_levels(0, 0.8, 0.8);
    state.refresh_channel_peak_hold();

    quiet(&mut state, 0);
    for _ in 0..200 {
        state.refresh_channel_peak_hold();
    }

    assert!(
        state.mixer().channel_peak_hold[0][0] < 0.8,
        "the peak of the channel did not fall: {}",
        state.mixer().channel_peak_hold[0][0]
    );
}

#[test]
fn the_peak_of_a_channel_falls_only_on_its_own_deck() {
    let mut state = with_deck_levels(0, 0.8, 0.8);
    state.refresh_channel_peak_hold();

    quiet(&mut state, 0);
    for _ in 0..200 {
        state.refresh_channel_peak_hold();
    }

    // The second deck never saw a peak: it holds nothing.
    assert_eq!(state.mixer().channel_peak_hold[1][0], 0.0);
    assert_eq!(state.mixer().channel_peak_hold[1][1], 0.0);
}

#[test]
fn the_time_of_the_hold_of_a_channel_comes_from_the_settings_of_the_user() {
    let mut state = with_deck_levels(0, 0.8, 0.8);
    state.refresh_channel_peak_hold();

    // The shipped hold keeps the peak for a second: after twenty ticks
    // of a quiet channel the peak is still there.
    quiet(&mut state, 0);
    for _ in 0..20 {
        state.refresh_channel_peak_hold();
    }

    assert_eq!(state.mixer().channel_peak_hold[0][0], 0.8);

    // A hold of half a second lets the peak of the channel fall
    // earlier, exactly like the peak of the master output.
    let mut settings = meter();
    settings.peak_hold_seconds = 0.5;
    state.set_meter_settings(settings);

    quiet(&mut state, 0);
    for _ in 0..20 {
        state.refresh_channel_peak_hold();
    }

    assert!(
        state.mixer().channel_peak_hold[0][0] < 0.8,
        "the peak of the channel did not fall: {}",
        state.mixer().channel_peak_hold[0][0]
    );
}

#[test]
fn the_peak_of_a_channel_survives_a_level_that_is_not_a_number() {
    let mut state = with_deck_levels(0, f32::NAN, f32::NAN);

    state.refresh_channel_peak_hold();

    assert!(state.mixer().channel_peak_hold[0][0].is_finite());
    assert!(state.mixer().channel_peak_hold_age[0][0].is_finite());
    assert!(state.mixer().channel_peak_hold[0][1].is_finite());
    assert!(state.mixer().channel_peak_hold_age[0][1].is_finite());
}
