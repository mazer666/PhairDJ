// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/platter.rs — the settings of the platter and the vinyl brake.
//!
//! The platter is the hand of the DJ: the jog bend multiplies the speed
//! of a deck without touching the tempo of the user, and the vinyl brake
//! is the ramp that brings a deck to a stop and pauses it cleanly.
//!
//! Both are settings of the product, not constants of a module:
//!
//!   * `platter.vinyl_brake_duration_ms` — the length of the ramp of the
//!     brake.  The Settings panel offers three lengths (300 ms, 600 ms,
//!     1200 ms); the file may name any length the schema accepts.
//!   * `platter.jog_bend_min` / `platter.jog_bend_max` — the slowest and
//!     the fastest speed the bend may bend a deck to.  The normal speed
//!     (1.0) always lies between the two, so that the bend can be pushed
//!     in both directions.
//!
//! The three ranges of the bend that a DJ chooses from live in
//! [`JogBendPreset`]; they are a choice of the interface and not a
//! threshold of the engine: every range lies inside the limits the
//! engine accepts.
//!
//! The values live in `config/defaults.toml` and are read through
//! [`super::Settings`]; the defaults of this module are the shipped ones.

use serde::{Deserialize, Serialize};

/// The length of the ramp of the vinyl brake, in milliseconds.
pub const VINYL_BRAKE_DURATION_MS_DEFAULT: u32 = 600;

/// The shortest ramp the vinyl brake may run, in milliseconds.
pub const VINYL_BRAKE_DURATION_MS_MIN: u32 = 50;

/// The longest ramp the vinyl brake may run, in milliseconds.
pub const VINYL_BRAKE_DURATION_MS_MAX: u32 = 4000;

/// The lengths of the ramp the Settings panel offers, in milliseconds.
///
/// The three lengths are the ways a DJ chooses a brake: a short one for
/// a quick stop, the middle one for the everyday use and a long one for
/// the slow fade at the end of a track.
pub const VINYL_BRAKE_DURATION_OPTIONS: [u32; 3] = [300, 600, 1200];

/// The slowest speed the jog bend bends a deck to, as it is shipped.
pub const JOG_BEND_MIN_DEFAULT: f32 = 0.5;

/// The fastest speed the jog bend bends a deck to, as it is shipped.
pub const JOG_BEND_MAX_DEFAULT: f32 = 1.5;

/// The bend of a deck that means the normal speed.
pub const JOG_BEND_NEUTRAL: f32 = 1.0;

/// The slowest bend a DJ may configure.
pub const JOG_BEND_MIN_LIMIT: f32 = 0.25;

/// The fastest bend a DJ may configure.
pub const JOG_BEND_MAX_LIMIT: f32 = 2.0;

/// The biggest bend limit that still lies below the normal speed.
///
/// The limit keeps a margin to the normal speed: a limit that lay
/// exactly on 1.0 would turn the bend of the DJ into a switch.
pub const JOG_BEND_MIN_CEILING: f32 = 0.95;

/// The smallest bend limit that still lies above the normal speed.
pub const JOG_BEND_MAX_FLOOR: f32 = 1.05;

/// The settings of the platter and the vinyl brake.
///
/// The section lives in `config/defaults.toml` under `[platter]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatterSettings {
    /// The length of the ramp of the vinyl brake, in milliseconds.
    pub vinyl_brake_duration_ms: u32,
    /// The slowest speed the jog bend may bend a deck to.
    pub jog_bend_min: f32,
    /// The fastest speed the jog bend may bend a deck to.
    pub jog_bend_max: f32,
}

impl Default for PlatterSettings {
    fn default() -> Self {
        Self {
            vinyl_brake_duration_ms: VINYL_BRAKE_DURATION_MS_DEFAULT,
            jog_bend_min: JOG_BEND_MIN_DEFAULT,
            jog_bend_max: JOG_BEND_MAX_DEFAULT,
        }
    }
}

impl PlatterSettings {
    /// The length of the ramp of the vinyl brake, in milliseconds.
    ///
    /// The value is brought into the range the schema accepts, so that a
    /// hand-edited user file cannot ask the engine for a ramp it
    /// refuses.
    pub fn vinyl_brake_duration_ms(&self) -> u32 {
        clamp_vinyl_brake_duration_ms(self.vinyl_brake_duration_ms)
    }

    /// The slowest speed the jog bend may bend a deck to.
    pub fn jog_bend_min(&self) -> f32 {
        clamp_jog_bend_min(self.jog_bend_min)
    }

    /// The fastest speed the jog bend may bend a deck to.
    pub fn jog_bend_max(&self) -> f32 {
        clamp_jog_bend_max(self.jog_bend_max)
    }

    /// The range the jog bend may bend a deck to.
    ///
    /// The range always holds the normal speed, so that the bend can be
    /// pushed in both directions.
    pub fn jog_bend_range(&self) -> (f32, f32) {
        (self.jog_bend_min(), self.jog_bend_max())
    }

    /// The bend of a deck for a control that stands from zero to one.
    ///
    /// The middle of the control is the normal speed: a control at 0.5
    /// bends the deck to 1.0, a control below the middle slows it down
    /// and a control above the middle speeds it up.  The two halves are
    /// scaled separately, so that the normal speed stays in the middle
    /// whatever limits the DJ has chosen.
    pub fn jog_bend_from_normalized(&self, normalized: f32) -> f32 {
        let (minimum, maximum) = self.jog_bend_range();
        let value = if normalized.is_finite() {
            normalized.clamp(0.0, 1.0)
        } else {
            0.5
        };

        if value <= 0.5 {
            minimum + (value / 0.5) * (JOG_BEND_NEUTRAL - minimum)
        } else {
            JOG_BEND_NEUTRAL + ((value - 0.5) / 0.5) * (maximum - JOG_BEND_NEUTRAL)
        }
    }

    /// The control that stands from zero to one for a bend.
    ///
    /// The answer is the way back of [`Self::jog_bend_from_normalized`].
    pub fn normalized_from_jog_bend(&self, bend: f32) -> f32 {
        let (minimum, maximum) = self.jog_bend_range();
        let value = if bend.is_finite() {
            bend
        } else {
            JOG_BEND_NEUTRAL
        };

        if value <= JOG_BEND_NEUTRAL {
            0.5 * ((value - minimum) / (JOG_BEND_NEUTRAL - minimum))
        } else {
            0.5 + 0.5 * ((value - JOG_BEND_NEUTRAL) / (maximum - JOG_BEND_NEUTRAL))
        }
    }
}

/// Bring the length of the ramp of the vinyl brake into its range.
///
/// A length outside of the limits would give the engine a ramp it
/// refuses, so the value is limited instead.
pub fn clamp_vinyl_brake_duration_ms(milliseconds: u32) -> u32 {
    milliseconds.clamp(VINYL_BRAKE_DURATION_MS_MIN, VINYL_BRAKE_DURATION_MS_MAX)
}

/// Bring the slowest bend into its range.
///
/// The limit has to lie below the normal speed: a deck that cannot be
/// slowed down is not a deck a DJ can bend.
pub fn clamp_jog_bend_min(value: f32) -> f32 {
    if !value.is_finite() {
        return JOG_BEND_MIN_DEFAULT;
    }

    value.clamp(JOG_BEND_MIN_LIMIT, JOG_BEND_MIN_CEILING)
}

/// Bring the fastest bend into its range.
///
/// The limit has to lie above the normal speed: a deck that cannot be
/// sped up is not a deck a DJ can bend.
pub fn clamp_jog_bend_max(value: f32) -> f32 {
    if !value.is_finite() {
        return JOG_BEND_MAX_DEFAULT;
    }

    value.clamp(JOG_BEND_MAX_FLOOR, JOG_BEND_MAX_LIMIT)
}

/// A range of the jog bend a DJ chooses in the settings.
///
/// The Settings panel offers three ranges, the same three that a
/// controller of the trade carries: a narrow bend for the decks that
/// have to stay close to the tempo of the track, the everyday range and
/// the wide bend for the scratch and the manual mix.
///
/// The ranges are a choice of the interface, not a threshold of the
/// engine: every range lies inside the limits the engine accepts, and
/// the values of a range are written into the `[platter]` section of the
/// settings of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JogBendPreset {
    /// The narrow range: a quarter of the speed around the normal speed.
    Narrow,
    /// The everyday range: half of the speed around the normal speed.
    Standard,
    /// The wide range: three quarters of the speed around the normal
    /// speed.
    Wide,
}

impl JogBendPreset {
    /// The ranges in the order of the chips of the panel.
    pub const fn all() -> [JogBendPreset; 3] {
        [
            JogBendPreset::Narrow,
            JogBendPreset::Standard,
            JogBendPreset::Wide,
        ]
    }

    /// The name of the range on the chip of the panel.
    pub fn label(self) -> &'static str {
        match self {
            JogBendPreset::Narrow => "±25 %",
            JogBendPreset::Standard => "±50 %",
            JogBendPreset::Wide => "±75 %",
        }
    }

    /// The slowest and the fastest speed of the range.
    ///
    /// The normal speed (1.0) always lies between the two limits, so
    /// that the bend can be pushed in both directions.
    pub fn bounds(self) -> (f32, f32) {
        match self {
            JogBendPreset::Narrow => (0.75, 1.25),
            JogBendPreset::Standard => (0.50, 1.50),
            JogBendPreset::Wide => (0.25, 1.75),
        }
    }

    /// True when the range of the user is the range of this preset.
    ///
    /// The comparison allows for the rounding of the file: a range that
    /// was written as 0.7500001 still belongs to the narrow range.
    pub fn matches(self, minimum: f32, maximum: f32) -> bool {
        let (low, high) = self.bounds();

        (minimum - low).abs() <= RANGE_EPSILON && (maximum - high).abs() <= RANGE_EPSILON
    }
}

/// The difference below which two limits are the same limit.
///
/// The value is a rounding of the file: a range that was written with
/// more digits still belongs to the preset it came from.
const RANGE_EPSILON: f32 = 1.0e-4;
