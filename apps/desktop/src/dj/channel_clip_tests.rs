// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the clip latch of the channel strips.
//!
//! Every channel of the studio has a clip latch of its own: a peak of
//! a deck that reaches the full scale is counted once per passage over
//! full scale, stays visible for the time the user configured and can
//! be acknowledged with a click.  The tests cover the counting, the
//! fall of the latch and the reset.

use phairdj_audio::StereoLevels;
use phairdj_core::config::MeterSettings;

use super::*;

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// A studio whose deck A reads the given peak.
fn with_deck_levels(left: f32, right: f32) -> DjState {
    let mut state = headless();

    if let Some(deck) = state.deck_mut(0) {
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
    let mut state = with_deck_levels(1.05, 0.2);

    state.refresh_channel_clip_latch();

    assert!(state.deck_clip_latch_remaining(0) > 0.0);
    assert_eq!(state.deck_clip_events(0), 1);
}

#[test]
fn a_quiet_channel_latches_nothing() {
    let mut state = with_deck_levels(0.5, 0.2);

    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_latch_remaining(0), 0.0);
    assert_eq!(state.deck_clip_events(0), 0);
}

#[test]
fn a_clip_that_lasts_is_counted_once() {
    let mut state = with_deck_levels(1.05, 1.05);

    // Ten ticks of a clipping channel are one clip, not ten.
    for _ in 0..10 {
        state.refresh_channel_clip_latch();
    }

    assert_eq!(state.deck_clip_events(0), 1);
    assert_eq!(state.deck_clip_latch_remaining(0), 10.0);
}

#[test]
fn a_second_clip_is_counted_when_the_channel_was_quiet_in_between() {
    let mut state = with_deck_levels(1.05, 1.05);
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

    assert_eq!(state.deck_clip_events(0), 2);
}

#[test]
fn the_latch_of_a_clip_falls_when_the_channel_is_quiet() {
    let mut state = with_deck_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    if let Some(deck) = state.deck_mut(0) {
        deck.levels = StereoLevels {
            left: 0.2,
            right: 0.2,
        };
    }
    state.refresh_channel_clip_latch();

    assert!(state.deck_clip_latch_remaining(0) < 10.0);
    assert!(state.deck_clip_latch_remaining(0) > 9.0);
}

#[test]
fn the_latch_of_a_clip_falls_to_zero() {
    let mut state = with_deck_levels(1.05, 1.05);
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

    assert_eq!(state.deck_clip_latch_remaining(0), 0.0);
    assert_eq!(state.deck_clip_events(0), 1);
}

#[test]
fn a_click_on_the_badge_resets_the_latch_and_the_counter() {
    let mut state = with_deck_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    state.reset_deck_clip_latch(0);

    assert_eq!(state.deck_clip_latch_remaining(0), 0.0);
    assert_eq!(state.deck_clip_events(0), 0);
}

#[test]
fn the_two_channels_keep_a_latch_of_their_own() {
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

    assert_eq!(state.deck_clip_events(0), 1);
    assert_eq!(state.deck_clip_events(1), 0);
}

#[test]
fn a_reset_of_one_channel_leaves_the_other_one_alone() {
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

    assert_eq!(state.deck_clip_events(0), 0);
    assert_eq!(state.deck_clip_events(1), 1);
}

#[test]
fn a_reset_of_a_deck_that_does_not_exist_is_ignored() {
    let mut state = with_deck_levels(1.05, 1.05);
    state.refresh_channel_clip_latch();

    state.reset_deck_clip_latch(7);

    assert_eq!(state.deck_clip_events(0), 1);
}

#[test]
fn the_time_of_the_latch_comes_from_the_settings_of_the_user() {
    let mut state = with_deck_levels(1.05, 1.05);

    let mut settings = meter();
    settings.clip_latch_seconds = 20.0;
    state.set_meter_settings(settings);

    state.refresh_channel_clip_latch();

    assert_eq!(state.deck_clip_latch_remaining(0), 20.0);
}
