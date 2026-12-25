// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the meter of the master.
//!
//! The meter is the one part of the studio that shows a number the DJ
//! has to trust: the level of the output in dBFS, the peak that was
//! held, the state of the limiter and the clip that was latched.  The
//! tests cover the arithmetic of the meter, the state the tick of the
//! studio keeps and the settings of the user the meter works with.
//!
//! The two channels of the master count their clips apart: a peak that
//! reaches the full scale in the left channel latches the left side of
//! the badge and never the right one.

use phairdj_audio::StereoLevels;
use phairdj_core::config::MeterSettings;

use super::meters::{
    clip_latch_next, dbfs_to_linear, is_clipping, is_limiter_active, limiter_threshold_linear,
    linear_to_dbfs, meter_fraction, meter_zone, peak_hold_next, scale_label, MeterZone,
};
use super::*;

/// The length of one tick of the studio.
const TICK: f32 = 0.033;

/// The settings of the meter, as they are shipped.
fn meter() -> MeterSettings {
    MeterSettings::default()
}

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// A studio whose master output reads the given levels.
fn with_master_levels(left: f32, right: f32) -> DjState {
    let mut state = headless();
    state.mixer.master_levels = StereoLevels { left, right };
    state
}

// ---------------------------------------------------------------------------
// The conversion of the levels
// ---------------------------------------------------------------------------

#[test]
fn the_full_scale_reads_zero_decibels() {
    assert_eq!(linear_to_dbfs(1.0, &meter()), 0.0);
}

#[test]
fn the_half_scale_reads_minus_six_decibels() {
    assert_eq!(linear_to_dbfs(0.5, &meter()), -6.0);
}

#[test]
fn the_silence_reads_the_floor_of_the_meter() {
    assert_eq!(linear_to_dbfs(0.0, &meter()), -60.0);
}

#[test]
fn a_level_that_is_not_a_number_reads_the_floor_of_the_meter() {
    assert_eq!(linear_to_dbfs(f32::NAN, &meter()), -60.0);
    assert_eq!(linear_to_dbfs(f32::INFINITY, &meter()), -60.0);
    assert_eq!(linear_to_dbfs(f32::NEG_INFINITY, &meter()), -60.0);
}

#[test]
fn a_level_over_the_full_scale_reads_zero_decibels() {
    assert_eq!(linear_to_dbfs(1.5, &meter()), 0.0);
}

#[test]
fn a_level_under_the_floor_reads_the_floor_of_the_meter() {
    assert_eq!(linear_to_dbfs(0.0001, &meter()), -60.0);
}

#[test]
fn the_floor_of_the_meter_comes_from_the_settings_of_the_user() {
    let mut settings = meter();
    settings.meter_floor_dbfs = -90.0;

    // The silence reads the floor of the settings, and a level under the
    // floor of the shipped settings (-60 dBFS) is still read as itself.
    assert_eq!(linear_to_dbfs(0.0, &settings), -90.0);
    assert_eq!(linear_to_dbfs(0.0001, &settings), -80.0);
    assert_eq!(linear_to_dbfs(0.00001, &settings), -90.0);
}

#[test]
fn the_conversion_back_and_forth_keeps_the_level() {
    for linear in [0.01, 0.25, 0.5, 0.75, 1.0] {
        let decibels = linear_to_dbfs(linear, &meter());
        let back = dbfs_to_linear(decibels, &meter());

        assert!(
            (back - linear).abs() < 0.005,
            "{linear} became {decibels} dBFS and came back as {back}"
        );
    }
}

// ---------------------------------------------------------------------------
// The scale of the bar
// ---------------------------------------------------------------------------

#[test]
fn the_scale_of_the_bar_is_stretched_in_its_quiet_part() {
    // A signal at -24 dBFS fills half of the bar, a signal at -12 dBFS
    // three quarters of it: the quiet part of the scale is stretched.
    assert_eq!(meter_fraction(-24.0, &meter()), 0.5);
    assert_eq!(meter_fraction(-12.0, &meter()), 0.75);
    assert_eq!(meter_fraction(-6.0, &meter()), 0.9);
    assert_eq!(meter_fraction(0.0, &meter()), 1.0);
    assert_eq!(meter_fraction(-60.0, &meter()), 0.0);
}

#[test]
fn the_scale_of_the_bar_stays_inside_the_bar() {
    for decibels in [-120.0, -60.0, -30.0, -3.0, 0.0, 6.0] {
        let fraction = meter_fraction(decibels, &meter());

        assert!(
            (0.0..=1.0).contains(&fraction),
            "{decibels} dBFS filled {fraction} of the bar"
        );
    }
}

#[test]
fn the_scale_of_the_bar_starts_at_the_floor_of_the_settings() {
    let mut settings = meter();
    settings.meter_floor_dbfs = -30.0;

    assert_eq!(meter_fraction(-30.0, &settings), 0.0);
    assert_eq!(meter_fraction(-60.0, &settings), 0.0);
}

#[test]
fn the_zone_of_a_level_follows_the_scale() {
    assert_eq!(meter_zone(-30.0), MeterZone::Normal);
    assert_eq!(meter_zone(-12.0), MeterZone::Normal);
    assert_eq!(meter_zone(-9.0), MeterZone::High);
    assert_eq!(meter_zone(-6.0), MeterZone::High);
    assert_eq!(meter_zone(-3.0), MeterZone::Critical);
    assert_eq!(meter_zone(0.0), MeterZone::Critical);
}

#[test]
fn the_points_of_the_scale_are_named_with_short_numbers() {
    assert_eq!(scale_label(0.0), "0");
    assert_eq!(scale_label(-6.0), "-6");
    assert_eq!(scale_label(-12.0), "-12");
    assert_eq!(scale_label(-24.0), "-24");
}

// ---------------------------------------------------------------------------
// The limiter
// ---------------------------------------------------------------------------

#[test]
fn the_limiter_is_quiet_below_its_threshold() {
    assert!(!is_limiter_active(0.5, &meter()));
    assert!(!is_limiter_active(0.9, &meter()));
    assert!(!is_limiter_active(
        limiter_threshold_linear(&meter()) - 0.001,
        &meter()
    ));
}

#[test]
fn the_limiter_is_announced_from_its_threshold() {
    assert!(is_limiter_active(
        limiter_threshold_linear(&meter()),
        &meter()
    ));
    assert!(is_limiter_active(1.0, &meter()));
}

#[test]
fn the_threshold_of_the_limiter_comes_from_the_settings_of_the_user() {
    let mut settings = meter();
    settings.limiter_threshold_dbfs = -3.0;

    // A threshold of -3 dBFS is a linear amplitude of about 0.71: a peak
    // of 0.8 is above it, a peak of 0.5 is not.
    assert!(!is_limiter_active(0.5, &settings));
    assert!(is_limiter_active(0.8, &settings));
}

#[test]
fn a_level_that_is_not_a_number_never_announces_the_limiter() {
    assert!(!is_limiter_active(f32::NAN, &meter()));
    assert!(!is_limiter_active(f32::INFINITY, &meter()));
}

#[test]
fn the_threshold_of_the_limiter_is_the_same_in_decibels() {
    let decibels = linear_to_dbfs(limiter_threshold_linear(&meter()), &meter());

    assert!((decibels - (-0.7)).abs() <= 0.1);
}

#[test]
fn the_output_only_clips_when_it_reaches_the_full_scale() {
    assert!(!is_clipping(0.99, &meter()));
    assert!(is_clipping(1.0, &meter()));
    assert!(!is_clipping(f32::NAN, &meter()));
}

// ---------------------------------------------------------------------------
// The peak hold
// ---------------------------------------------------------------------------

#[test]
fn the_peak_hold_follows_a_louder_signal() {
    let (hold, age) = peak_hold_next(0.2, 0.0, 0.8, TICK, 1.0);

    assert_eq!(hold, 0.8);
    assert_eq!(age, 0.0);
}

#[test]
fn the_peak_hold_keeps_a_peak_for_a_moment() {
    let (hold, age) = peak_hold_next(0.8, 0.0, 0.1, TICK, 1.0);

    assert_eq!(hold, 0.8);
    assert_eq!(age, TICK);
}

#[test]
fn the_peak_hold_falls_after_it_has_been_held() {
    // The peak is held for a second; half a second more makes it fall.
    let (hold, age) = peak_hold_next(0.8, 0.0, 0.1, 1.5, 1.0);

    assert!(hold < 0.8, "the peak did not fall: {hold}");
    assert!(hold > 0.1, "the peak fell below the signal: {hold}");
    assert_eq!(age, 1.5);
}

#[test]
fn the_time_of_the_peak_hold_comes_from_the_settings_of_the_user() {
    // A peak hold of half a second lets the peak fall earlier than the
    // second of the shipped settings.
    let (hold, _) = peak_hold_next(0.8, 0.0, 0.1, 0.6, 0.5);

    assert!(hold < 0.8, "the peak did not fall: {hold}");
}

#[test]
fn the_peak_hold_falls_slower_than_the_level_of_the_engine() {
    // The meter of the engine falls with 20 dB per second; the held peak
    // falls slower, so it outlives the level that produced it.
    let (hold, _) = peak_hold_next(0.8, 0.0, 0.0, 1.5, 1.0);
    let decibels = linear_to_dbfs(hold, &meter());

    assert!(decibels > -12.0, "the peak fell too fast: {decibels} dBFS");
}

#[test]
fn the_peak_hold_never_falls_below_the_signal() {
    let (hold, _) = peak_hold_next(0.8, 5.0, 0.5, 0.5, 1.0);

    assert_eq!(hold, 0.5);
}

#[test]
fn the_peak_hold_survives_a_level_that_is_not_a_number() {
    let (hold, age) = peak_hold_next(f32::NAN, f32::NAN, f32::NAN, TICK, 1.0);

    assert!(hold.is_finite());
    assert!(age.is_finite());
}

// ---------------------------------------------------------------------------
// The clip latch
// ---------------------------------------------------------------------------

#[test]
fn a_clip_latches_the_badge_of_the_meter() {
    let mut state = with_master_levels(1.05, 0.2);

    state.refresh_clip_latch();

    // The left channel clips: only its side of the badge is latched.
    assert!(state.mixer().clip_latch_remaining[0] > 0.0);
    assert_eq!(state.mixer().clip_events[0], 1);
    assert_eq!(state.mixer().clip_latch_remaining[1], 0.0);
    assert_eq!(state.mixer().clip_events[1], 0);
}

#[test]
fn a_clip_in_the_left_channel_never_latches_the_right_one() {
    let mut state = with_master_levels(1.05, 0.2);

    // Ten ticks of a clipping left channel: the right channel stays
    // quiet and is never latched.
    for _ in 0..10 {
        state.refresh_clip_latch();
    }

    assert_eq!(state.mixer().clip_events[0], 1);
    assert!(state.mixer().clip_latch_remaining[0] > 0.0);
    assert_eq!(state.mixer().clip_events[1], 0);
    assert_eq!(state.mixer().clip_latch_remaining[1], 0.0);
}

#[test]
fn a_clip_in_the_right_channel_never_latches_the_left_one() {
    let mut state = with_master_levels(0.2, 1.05);

    for _ in 0..10 {
        state.refresh_clip_latch();
    }

    assert_eq!(state.mixer().clip_events[1], 1);
    assert!(state.mixer().clip_latch_remaining[1] > 0.0);
    assert_eq!(state.mixer().clip_events[0], 0);
    assert_eq!(state.mixer().clip_latch_remaining[0], 0.0);
}

#[test]
fn the_two_channels_count_their_clips_apart() {
    let mut state = with_master_levels(1.05, 1.05);

    state.refresh_clip_latch();

    assert_eq!(state.mixer().clip_events[0], 1);
    assert_eq!(state.mixer().clip_events[1], 1);

    // The output is quiet again and clips a second time — this time in
    // the left channel alone.  The right channel keeps its own count.
    state.mixer.master_levels = StereoLevels {
        left: 0.2,
        right: 0.2,
    };
    state.refresh_clip_latch();
    state.mixer.master_levels = StereoLevels {
        left: 1.05,
        right: 0.2,
    };
    state.refresh_clip_latch();

    assert_eq!(state.mixer().clip_events[0], 2);
    assert_eq!(state.mixer().clip_events[1], 1);
}

#[test]
fn a_quiet_output_latches_nothing() {
    let mut state = with_master_levels(0.5, 0.2);

    state.refresh_clip_latch();

    assert_eq!(state.mixer().clip_latch_remaining[0], 0.0);
    assert_eq!(state.mixer().clip_latch_remaining[1], 0.0);
    assert_eq!(state.mixer().clip_events[0], 0);
    assert_eq!(state.mixer().clip_events[1], 0);
}

#[test]
fn a_clip_that_lasts_is_counted_once() {
    let mut state = with_master_levels(1.05, 1.05);

    // Ten ticks of a clipping output are one clip, not ten.
    for _ in 0..10 {
        state.refresh_clip_latch();
    }

    assert_eq!(state.mixer().clip_events[0], 1);
    assert_eq!(state.mixer().clip_events[1], 1);
    assert_eq!(state.mixer().clip_latch_remaining[0], 10.0);
    assert_eq!(state.mixer().clip_latch_remaining[1], 10.0);
}

#[test]
fn a_second_clip_is_counted_when_the_output_was_quiet_in_between() {
    let mut state = with_master_levels(1.05, 1.05);
    state.refresh_clip_latch();

    // The output is quiet again: the latch falls.
    state.mixer.master_levels = StereoLevels {
        left: 0.2,
        right: 0.2,
    };
    state.refresh_clip_latch();

    // A second passage over full scale is a second clip.
    state.mixer.master_levels = StereoLevels {
        left: 1.05,
        right: 1.05,
    };
    state.refresh_clip_latch();

    assert_eq!(state.mixer().clip_events[0], 2);
    assert_eq!(state.mixer().clip_events[1], 2);
}

#[test]
fn the_latch_of_a_clip_falls_when_the_output_is_quiet() {
    let mut state = with_master_levels(1.05, 1.05);
    state.refresh_clip_latch();

    state.mixer.master_levels = StereoLevels {
        left: 0.2,
        right: 0.2,
    };
    state.refresh_clip_latch();

    assert!(state.mixer().clip_latch_remaining[0] < 10.0);
    assert!(state.mixer().clip_latch_remaining[0] > 9.0);
}

#[test]
fn the_latch_of_a_clip_falls_to_zero() {
    let mut state = with_master_levels(1.05, 1.05);
    state.refresh_clip_latch();

    state.mixer.master_levels = StereoLevels {
        left: 0.2,
        right: 0.2,
    };
    for _ in 0..400 {
        state.refresh_clip_latch();
    }

    assert_eq!(state.mixer().clip_latch_remaining[0], 0.0);
    assert_eq!(state.mixer().clip_events[0], 1);
}

#[test]
fn a_click_on_the_badge_resets_the_latch_and_the_counter() {
    let mut state = with_master_levels(1.05, 1.05);
    state.refresh_clip_latch();

    state.reset_clip_latch();

    assert_eq!(state.mixer().clip_latch_remaining[0], 0.0);
    assert_eq!(state.mixer().clip_events[0], 0);
}

#[test]
fn a_click_on_the_badge_clears_both_channels() {
    let mut state = with_master_levels(1.05, 1.05);
    state.refresh_clip_latch();

    assert!(state.mixer().clip_latch_remaining[0] > 0.0);
    assert!(state.mixer().clip_latch_remaining[1] > 0.0);

    // The badge shows one latch, so the acknowledgement covers the left
    // and the right channel alike.
    state.reset_clip_latch();

    assert_eq!(state.mixer().clip_latch_remaining[0], 0.0);
    assert_eq!(state.mixer().clip_latch_remaining[1], 0.0);
    assert_eq!(state.mixer().clip_events[0], 0);
    assert_eq!(state.mixer().clip_events[1], 0);
    assert!(!state.mixer().clip_active[0]);
    assert!(!state.mixer().clip_active[1]);
}

#[test]
fn the_latch_and_the_counter_of_a_channel_are_read_back() {
    let mut state = with_master_levels(1.05, 0.2);
    state.refresh_clip_latch();

    assert_eq!(state.master_clip_events(0), 1);
    assert!(state.master_clip_latch_remaining(0) > 0.0);
    assert_eq!(state.master_clip_events(1), 0);
    assert_eq!(state.master_clip_latch_remaining(1), 0.0);
}

#[test]
fn the_time_of_the_latch_comes_from_the_settings_of_the_user() {
    let mut state = with_master_levels(1.05, 1.05);

    let mut settings = meter();
    settings.clip_latch_seconds = 30.0;
    state.set_meter_settings(settings);

    state.refresh_clip_latch();

    assert_eq!(state.mixer().clip_latch_remaining[0], 30.0);
    assert_eq!(state.mixer().clip_latch_remaining[1], 30.0);
}

#[test]
fn the_helper_of_the_latch_counts_a_passage_once() {
    let mut latch = 0.0;
    let mut active = false;
    let mut events = 0;

    // Ten ticks of a clipping signal are one clip.
    for _ in 0..10 {
        clip_latch_next(&mut latch, &mut active, &mut events, 1.05, &meter(), TICK);
    }
    assert_eq!(events, 1);
    assert!(active);

    // The signal falls: the latch falls with the tick.
    clip_latch_next(&mut latch, &mut active, &mut events, 0.2, &meter(), TICK);
    assert!(!active);
    assert!(latch < 10.0);
    assert!(latch > 9.0);
}

// ---------------------------------------------------------------------------
// The label of the badge of a clip
// ---------------------------------------------------------------------------

#[test]
fn the_badge_names_the_side_that_clipped() {
    assert_eq!(clip_badge_label([0, 0]), "CLIP");
    assert_eq!(clip_badge_label([3, 0]), "CLIP L×3");
    assert_eq!(clip_badge_label([0, 2]), "CLIP R×2");
    assert_eq!(clip_badge_label([3, 2]), "CLIP L×3 R×2");
}

#[test]
fn a_side_that_never_clipped_is_left_out_of_the_badge() {
    // The badge stays as short as the DJ needs it: a side without a
    // clip is not named.
    assert!(!clip_badge_label([0, 2]).contains("L×"));
    assert!(clip_badge_label([0, 2]).contains("R×"));
    assert!(clip_badge_label([3, 0]).contains("L×"));
    assert!(!clip_badge_label([3, 0]).contains("R×"));
}

#[test]
fn the_master_and_the_deck_share_the_wording_of_the_badge() {
    let mut state = with_master_levels(1.05, 1.05);
    state.refresh_clip_latch();

    // The badge of the master and the badge of a deck are written by
    // the same helper, so they can never disagree about the wording.
    let master = clip_badge_label([state.master_clip_events(0), state.master_clip_events(1)]);

    assert_eq!(master, "CLIP L×1 R×1");
    assert_eq!(clip_badge_label([1, 1]), master);
}

// ---------------------------------------------------------------------------
// The settings of the meter
// ---------------------------------------------------------------------------

#[test]
fn the_studio_works_with_the_settings_of_the_user() {
    let mut state = headless();

    let mut settings = meter();
    settings.meter_floor_dbfs = -80.0;
    settings.limiter_threshold_dbfs = -3.0;
    settings.peak_hold_seconds = 2.0;
    settings.clip_latch_seconds = 5.0;

    state.set_meter_settings(settings);

    assert_eq!(state.meter_settings().meter_floor_dbfs, -80.0);
    assert_eq!(state.meter_settings().limiter_threshold_dbfs, -3.0);
    assert_eq!(state.meter_settings().peak_hold_seconds, 2.0);
    assert_eq!(state.meter_settings().clip_latch_seconds, 5.0);
    assert_eq!(state.mixer().meter, settings);
}
