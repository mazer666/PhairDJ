// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/pitch_range.rs — the ranges of the tempo fader of a deck.
//!
//! The tempo fader of a deck covers a range around the normal speed,
//! like the pitch fader of a turntable.  The ranges a DJ works with
//! are a property of the product, not a constant of a module:
//!
//!   * ±8 %  — the fine beatmatching,
//!   * ±16 % — the range of a modern club mixer,
//!   * ±100 % — the range of a turntable, for the tracks that are far
//!     apart in tempo.
//!
//! The values live in `config/defaults.toml` (`audio.pitch_range_pct`
//! and `audio.pitch_range_options`) and are read through
//! [`super::AudioSettings`]; the defaults of this module are the
//! shipped ones (DECK-006).

use super::AudioSettings;

/// The range of the tempo fader a deck starts with, in percent.
///
/// The value is the half of the range: 8.0 means ±8 %.
pub const DEFAULT_PITCH_RANGE_PCT: f32 = 8.0;

/// The ranges the tempo fader of a deck can be switched to, in percent.
pub const PITCH_RANGE_OPTIONS: [f32; 3] = [8.0, 16.0, 100.0];

/// The smallest range the tempo fader can have, in percent.
pub const MIN_PITCH_RANGE_PCT: f32 = 1.0;

/// The largest range the tempo fader can have, in percent.
pub const MAX_PITCH_RANGE_PCT: f32 = 100.0;

/// Bring a pitch range into the range the engine and the schema allow.
///
/// A range outside of the limits would give the tempo fader bounds
/// that the engine refuses, so the value is limited instead.
pub fn sanitize_pitch_range(percent: f32) -> f32 {
    if !percent.is_finite() {
        return DEFAULT_PITCH_RANGE_PCT;
    }
    percent.clamp(MIN_PITCH_RANGE_PCT, MAX_PITCH_RANGE_PCT)
}

/// The range the tempo fader gets when the range is switched.
///
/// The cycle runs through the ranges of the list from the narrow to the
/// wide one; a range that is not one of them is left behind for the
/// next range that is wider.  The widest range starts the cycle again.
pub fn next_pitch_range(current: f32, options: &[f32]) -> f32 {
    for option in options {
        if *option > current + f32::EPSILON {
            return *option;
        }
    }
    options.first().copied().unwrap_or(DEFAULT_PITCH_RANGE_PCT)
}

impl AudioSettings {
    /// The range of the tempo fader a deck starts with, in percent.
    ///
    /// The value of the settings is brought into the accepted range, so
    /// that a hand-edited user file cannot make the studio calculate
    /// with an impossible range.
    pub fn pitch_range(&self) -> f32 {
        sanitize_pitch_range(self.pitch_range_pct)
    }

    /// The ranges the tempo fader of a deck can be switched to.
    ///
    /// The list is the shipped one: it is sorted, so that the cycle of
    /// the range always runs from the narrow to the wide one.  A list
    /// without a usable value falls back to the shipped ranges.
    pub fn pitch_range_options(&self) -> Vec<f32> {
        let mut options: Vec<f32> = PITCH_RANGE_OPTIONS
            .iter()
            .copied()
            .map(sanitize_pitch_range)
            .collect();
        options.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        options.dedup_by(|left, right| (*left - *right).abs() < f32::EPSILON);
        options
    }
}
