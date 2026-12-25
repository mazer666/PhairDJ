// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/meters.rs — the settings of the level meter of the master.
//!
//! The meter of the master shows what the engine measures behind the
//! limiter of the output: the level in dBFS, the peak that was held and
//! the state of the limiter.  Four numbers decide how it behaves:
//!
//!   * the floor of the scale, the quietest level the meter names;
//!   * the threshold of the limiter, the level from which the engine has
//!     to hold the peak back;
//!   * the time the peak hold keeps a peak before it falls;
//!   * the time the clip latch keeps a clip visible, so a DJ does not
//!     miss a peak that was over full scale for a moment.
//!
//! The values live here, not in the interface: the studio, the meter of
//! the master and the tests read them from this module, so there is only
//! one place that knows how the meter behaves.
//!
//! The defaults are the shipped ones of `config/defaults.toml`; a user
//! file without these keys keeps them (see the serde defaults of
//! [`MeterSettings`]).

use serde::{Deserialize, Serialize};

use super::AudioSettings;

// ---------------------------------------------------------------------------
// The defaults and the ranges
// ---------------------------------------------------------------------------

/// The lowest level the meter shows by default, in dBFS.
pub const METER_FLOOR_DBFS_DEFAULT: f32 = -60.0;

/// The quietest floor the meter accepts, in dBFS.
pub const METER_FLOOR_DBFS_MIN: f32 = -90.0;

/// The loudest floor the meter accepts, in dBFS.
pub const METER_FLOOR_DBFS_MAX: f32 = -30.0;

/// The level from which the limiter of the engine works, by default.
///
/// The limiter of the engine sits at `-0.3` dBFS; a master output that
/// reaches `-0.7` dBFS after the limiter has run means that the limiter
/// had to work for that peak.
pub const LIMITER_THRESHOLD_DBFS_DEFAULT: f32 = -0.7;

/// The quietest threshold the limiter of the meter accepts, in dBFS.
pub const LIMITER_THRESHOLD_DBFS_MIN: f32 = -6.0;

/// The loudest threshold the limiter of the meter accepts, in dBFS.
pub const LIMITER_THRESHOLD_DBFS_MAX: f32 = 0.0;

/// The number of seconds the peak hold keeps a peak by default.
pub const PEAK_HOLD_SECONDS_DEFAULT: f32 = 1.0;

/// The shortest peak hold the meter accepts, in seconds.
pub const PEAK_HOLD_SECONDS_MIN: f32 = 0.2;

/// The longest peak hold the meter accepts, in seconds.
pub const PEAK_HOLD_SECONDS_MAX: f32 = 5.0;

/// The number of seconds the clip latch keeps a clip visible, by default.
pub const CLIP_LATCH_SECONDS_DEFAULT: f32 = 10.0;

/// The shortest clip latch the meter accepts, in seconds.
pub const CLIP_LATCH_SECONDS_MIN: f32 = 1.0;

/// The longest clip latch the meter accepts, in seconds.
pub const CLIP_LATCH_SECONDS_MAX: f32 = 30.0;

// ---------------------------------------------------------------------------
// The scale of the meter
// ---------------------------------------------------------------------------

/// The level from which the bar of the meter turns amber, in dBFS.
pub const METER_AMBER_DBFS: f32 = -12.0;

/// The level from which the bar of the meter turns red, in dBFS.
pub const METER_RED_DBFS: f32 = -6.0;

/// The level at which the output of the master clips, in dBFS.
///
/// A peak at or above this level reached the ceiling of the output: the
/// limiter did not catch it.
pub const CLIP_THRESHOLD_DBFS: f32 = 0.0;

/// The points of the scale that the meter names, in dBFS.
///
/// The list is ordered from the loudest point to the quietest one; the
/// meter draws a tick and a label at every point of it.
pub const METER_SCALE_LABELS: [f32; 4] = [0.0, -6.0, -12.0, -24.0];

// ---------------------------------------------------------------------------
// The settings
// ---------------------------------------------------------------------------

/// The settings of the level meter of the master.
///
/// The struct is the single runtime shape of the meter: the audio
/// settings of the user file carry the four values, and the studio works
/// with this struct.
///
/// Every field has a serde default, so a user file that was written
/// before the meter had settings still loads: the meter then works with
/// the shipped defaults.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeterSettings {
    /// The lowest level the meter shows, in dBFS.
    pub meter_floor_dbfs: f32,
    /// The level from which the limiter of the engine holds the peak back.
    pub limiter_threshold_dbfs: f32,
    /// The number of seconds the peak hold keeps a peak before it falls.
    pub peak_hold_seconds: f32,
    /// The number of seconds a clip stays visible in the meter.
    pub clip_latch_seconds: f32,
}

impl Default for MeterSettings {
    fn default() -> Self {
        Self {
            meter_floor_dbfs: METER_FLOOR_DBFS_DEFAULT,
            limiter_threshold_dbfs: LIMITER_THRESHOLD_DBFS_DEFAULT,
            peak_hold_seconds: PEAK_HOLD_SECONDS_DEFAULT,
            clip_latch_seconds: CLIP_LATCH_SECONDS_DEFAULT,
        }
    }
}

impl AudioSettings {
    /// The settings of the level meter of the master.
    ///
    /// The values are brought into the range the meter accepts, so a
    /// hand-edited user file cannot ask for a floor, a threshold or a
    /// time the meter refuses.
    pub fn meter(&self) -> MeterSettings {
        MeterSettings {
            meter_floor_dbfs: clamp_meter_floor_dbfs(self.meter_floor_dbfs),
            limiter_threshold_dbfs: clamp_limiter_threshold_dbfs(self.limiter_threshold_dbfs),
            peak_hold_seconds: clamp_peak_hold_seconds(self.peak_hold_seconds),
            clip_latch_seconds: clamp_clip_latch_seconds(self.clip_latch_seconds),
        }
    }
}

// ---------------------------------------------------------------------------
// The clamps
// ---------------------------------------------------------------------------

/// A floor of the meter that is inside the accepted range.
///
/// A value that is not a number falls back to the shipped default.
pub fn clamp_meter_floor_dbfs(floor_dbfs: f32) -> f32 {
    if !floor_dbfs.is_finite() {
        return METER_FLOOR_DBFS_DEFAULT;
    }

    floor_dbfs.clamp(METER_FLOOR_DBFS_MIN, METER_FLOOR_DBFS_MAX)
}

/// A threshold of the limiter that is inside the accepted range.
///
/// A value that is not a number falls back to the shipped default.
pub fn clamp_limiter_threshold_dbfs(threshold_dbfs: f32) -> f32 {
    if !threshold_dbfs.is_finite() {
        return LIMITER_THRESHOLD_DBFS_DEFAULT;
    }

    threshold_dbfs.clamp(LIMITER_THRESHOLD_DBFS_MIN, LIMITER_THRESHOLD_DBFS_MAX)
}

/// A time of the peak hold that is inside the accepted range.
///
/// A value that is not a number falls back to the shipped default.
pub fn clamp_peak_hold_seconds(seconds: f32) -> f32 {
    if !seconds.is_finite() {
        return PEAK_HOLD_SECONDS_DEFAULT;
    }

    seconds.clamp(PEAK_HOLD_SECONDS_MIN, PEAK_HOLD_SECONDS_MAX)
}

/// A time of the clip latch that is inside the accepted range.
///
/// A value that is not a number falls back to the shipped default.
pub fn clamp_clip_latch_seconds(seconds: f32) -> f32 {
    if !seconds.is_finite() {
        return CLIP_LATCH_SECONDS_DEFAULT;
    }

    seconds.clamp(CLIP_LATCH_SECONDS_MIN, CLIP_LATCH_SECONDS_MAX)
}

#[cfg(test)]
mod tests;
