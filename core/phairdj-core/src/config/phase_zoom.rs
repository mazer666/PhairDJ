// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/phase_zoom.rs — the zoom of the phase waveform strip.
//!
//! The strip of the phase waveform shows a window of seconds around the
//! playhead of each deck.  The zoom factor of the user decides how wide
//! that window is: at 1x the strip shows the shipped window of six
//! seconds on each side, at 4x only a second and a half — close enough
//! to read a transient, wide enough to see the beat that is coming.
//!
//! The levels are fixed: 0.5x (overview), 1x (default), 2x (tight) and
//! 4x (transient).  A factor is always one of them, so that the readout
//! of the strip, the arithmetic of the window and the setting of the user
//! cannot disagree with each other.
//!
//! The factor is a setting of the user ([`super::UiSettings`]): the
//! strip starts in the level the DJ chose last.

use super::UiSettings;

/// The zoom levels of the phase strip, from the widest to the tightest
/// window.
pub const PHASE_ZOOM_LEVELS: [f32; 4] = [0.5, 1.0, 2.0, 4.0];

/// The zoom level the strip starts with.
pub const PHASE_ZOOM_DEFAULT: f32 = 1.0;

/// The widest zoom the user may choose.
///
/// The bound is the factor of the widest level of the strip.
pub const PHASE_ZOOM_MIN: f32 = 0.5;

/// The tightest zoom the user may choose.
///
/// The bound is the factor of the tightest level of the strip.
pub const PHASE_ZOOM_MAX: f32 = 4.0;

/// The half width of the window of the strip at 1x, in seconds.
///
/// Six seconds on each side of the playhead are enough to see the beats
/// that are coming and the beats that just went by.
pub const PHASE_ZOOM_BASE_SECONDS: f32 = 6.0;

/// The number of seconds the strip shows on each side of the playhead.
///
/// The window shrinks when the user zooms in and grows when the user
/// zooms out; the factor is clamped first, so a broken factor cannot
/// make the window vanish or swallow the whole track.
pub fn zoom_window_seconds(base_seconds: f32, zoom_factor: f32) -> f32 {
    let factor = clamp_zoom_factor(zoom_factor);

    if !base_seconds.is_finite() || base_seconds <= 0.0 {
        return PHASE_ZOOM_BASE_SECONDS / factor;
    }

    base_seconds / factor
}

/// The factor the strip is allowed to work with.
///
/// A factor that is not one of the levels is pulled to the nearest one;
/// a factor that is not a number at all — or one that is not positive —
/// falls back to the default.  The zoom never leaves the shipped levels.
pub fn clamp_zoom_factor(zoom_factor: f32) -> f32 {
    if !zoom_factor.is_finite() || zoom_factor <= 0.0 {
        return PHASE_ZOOM_DEFAULT;
    }

    PHASE_ZOOM_LEVELS[level_index(zoom_factor)]
}

/// The factor the strip shows when the user zooms in.
///
/// The tightest level is the end of the road: the factor stays there
/// instead of running past it.
pub fn zoom_in(zoom_factor: f32) -> f32 {
    let index = level_index(zoom_factor);

    PHASE_ZOOM_LEVELS[(index + 1).min(PHASE_ZOOM_LEVELS.len() - 1)]
}

/// The factor the strip shows when the user zooms out.
///
/// The widest level is the end of the road: the factor stays there
/// instead of running past it.
pub fn zoom_out(zoom_factor: f32) -> f32 {
    let index = level_index(zoom_factor);

    PHASE_ZOOM_LEVELS[index.saturating_sub(1)]
}

/// The readout of a factor for the user.
pub fn zoom_label(zoom_factor: f32) -> String {
    let factor = clamp_zoom_factor(zoom_factor);

    if (factor - factor.round()).abs() < 1e-6 {
        format!("{}x", factor.round() as i32)
    } else {
        format!("{factor:.1}x")
    }
}

/// The index of the level that is nearest to a factor.
fn level_index(zoom_factor: f32) -> usize {
    if !zoom_factor.is_finite() {
        return 1;
    }

    let mut nearest = 0;

    for (index, level) in PHASE_ZOOM_LEVELS.iter().enumerate() {
        if (zoom_factor - level).abs() < (zoom_factor - PHASE_ZOOM_LEVELS[nearest]).abs() {
            nearest = index;
        }
    }

    nearest
}

impl UiSettings {
    /// The zoom factor of the phase waveform strip.
    ///
    /// The value of the user is pulled to the nearest shipped level, so
    /// the strip and the setting always name the same window.
    pub fn phase_zoom_factor(&self) -> f32 {
        clamp_zoom_factor(self.phase_zoom_factor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_shrinks_with_the_zoom_and_grows_against_it() {
        // The window is the base window divided by the factor: at 4x
        // the strip shows a quarter of the seconds of the base.
        assert!((zoom_window_seconds(6.0, 0.5) - 12.0).abs() < 1e-4);
        assert!((zoom_window_seconds(6.0, 1.0) - 6.0).abs() < 1e-4);
        assert!((zoom_window_seconds(6.0, 2.0) - 3.0).abs() < 1e-4);
        assert!((zoom_window_seconds(6.0, 4.0) - 1.5).abs() < 1e-4);
    }

    #[test]
    fn a_broken_factor_falls_back_to_the_default_window() {
        assert!((zoom_window_seconds(6.0, f32::NAN) - 6.0).abs() < 1e-4);
        assert!((zoom_window_seconds(6.0, f32::INFINITY) - 6.0).abs() < 1e-4);
        assert!((zoom_window_seconds(6.0, -3.0) - 6.0).abs() < 1e-4);
    }

    #[test]
    fn a_base_window_without_seconds_falls_back_to_the_shipped_one() {
        assert!((zoom_window_seconds(0.0, 2.0) - 3.0).abs() < 1e-4);
        assert!((zoom_window_seconds(f32::NAN, 2.0) - 3.0).abs() < 1e-4);
    }

    #[test]
    fn the_zoom_in_stops_at_the_tightest_level() {
        assert_eq!(zoom_in(0.5), 1.0);
        assert_eq!(zoom_in(1.0), 2.0);
        assert_eq!(zoom_in(2.0), 4.0);
        assert_eq!(zoom_in(4.0), 4.0);
    }

    #[test]
    fn the_zoom_out_stops_at_the_widest_level() {
        assert_eq!(zoom_out(4.0), 2.0);
        assert_eq!(zoom_out(2.0), 1.0);
        assert_eq!(zoom_out(1.0), 0.5);
        assert_eq!(zoom_out(0.5), 0.5);
    }

    #[test]
    fn a_factor_between_two_levels_is_pulled_to_the_nearest_one() {
        assert_eq!(clamp_zoom_factor(1.4), 1.0);
        assert_eq!(clamp_zoom_factor(1.6), 2.0);
        assert_eq!(clamp_zoom_factor(9.0), 4.0);
        assert_eq!(clamp_zoom_factor(0.01), 0.5);
        assert_eq!(clamp_zoom_factor(f32::NAN), PHASE_ZOOM_DEFAULT);
        assert_eq!(clamp_zoom_factor(-3.0), PHASE_ZOOM_DEFAULT);
    }

    #[test]
    fn the_readout_names_the_level_of_the_factor() {
        assert_eq!(zoom_label(0.5), "0.5x");
        assert_eq!(zoom_label(1.0), "1x");
        assert_eq!(zoom_label(2.0), "2x");
        assert_eq!(zoom_label(4.0), "4x");
    }

    #[test]
    fn every_level_lies_inside_the_bounds_of_the_setting() {
        for level in PHASE_ZOOM_LEVELS {
            assert!((PHASE_ZOOM_MIN..=PHASE_ZOOM_MAX).contains(&level));
        }
    }

    #[test]
    fn the_setting_of_the_user_is_pulled_to_a_shipped_level() {
        let mut settings = UiSettings::default();
        assert_eq!(settings.phase_zoom_factor(), PHASE_ZOOM_DEFAULT);

        settings.phase_zoom_factor = 3.0;
        assert_eq!(settings.phase_zoom_factor(), 2.0);

        settings.phase_zoom_factor = 99.0;
        assert_eq!(settings.phase_zoom_factor(), PHASE_ZOOM_MAX);

        settings.phase_zoom_factor = 0.1;
        assert_eq!(settings.phase_zoom_factor(), PHASE_ZOOM_MIN);

        settings.phase_zoom_factor = f32::NAN;
        assert_eq!(settings.phase_zoom_factor(), PHASE_ZOOM_DEFAULT);
    }
}
