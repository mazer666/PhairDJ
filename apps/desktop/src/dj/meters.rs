// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/meters.rs — the numbers behind the level meter of the master.
//!
//! The meter of the master shows what the engine measures at the output:
//! two bars, the peak that was held and the state of the limiter.  The
//! arithmetic behind that lives here, away from the engine and away from
//! the interface, so that it can be tested without a device and without
//! a window.
//!
//! The rules of the meter:
//!
//!   * a level is shown in dBFS between `-60` dBFS and `0` dBFS; a
//!     level under the floor is shown as the floor, because a meter
//!     that reads `-120` dBFS tells the DJ nothing;
//!   * the scale of the bar is not linear in the decibels: the quiet
//!     part of the scale is stretched, so a track that plays at
//!     `-20` dBFS does not look like a track that plays at full power;
//!   * the peak hold keeps a peak for a moment and then falls slowly,
//!     so a short transient stays visible;
//!   * the limiter of the engine is announced from `-0.7` dBFS, which is
//!     the level from which the engine has to hold the peak back.

use super::{DjState, TICK_INTERVAL};

/// The lowest level the meter shows, in dBFS.
pub const METER_FLOOR_DBFS: f32 = -60.0;

/// The level from which the bar of the meter turns amber, in dBFS.
pub const METER_AMBER_DBFS: f32 = -12.0;

/// The level from which the bar of the meter turns red, in dBFS.
pub const METER_RED_DBFS: f32 = -6.0;

/// The level from which the limiter of the engine holds the peak back.
///
/// The limiter of the engine sits at `-0.3` dBFS; a master output that
/// reaches `-0.7` dBFS after the limiter has run means that the limiter
/// had to work for that peak.
pub const LIMITER_THRESHOLD_DBFS: f32 = -0.7;

/// The number of seconds the peak hold keeps a peak before it falls.
pub const PEAK_HOLD_SECONDS: f32 = 1.0;

/// How fast the peak hold falls, in dB per second.
///
/// The fall is slower than the decay of the meter of the engine, so the
/// held peak outlives the level that produced it.
pub const PEAK_HOLD_DECAY_DB_PER_SECOND: f32 = 12.0;

/// The points of the scale of the bar, in dBFS and in percent of the bar.
///
/// The quiet part of the scale takes half of the bar, so a signal that
/// plays at `-24` dBFS is still clearly visible.
const METER_SCALE: [(f32, f32); 5] = [
    (-60.0, 0.0),
    (-24.0, 0.50),
    (-12.0, 0.75),
    (-6.0, 0.90),
    (0.0, 1.0),
];

/// The zone of the scale a level lies in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterZone {
    /// The level is in the comfortable part of the scale.
    Normal,
    /// The level is high and leaves little headroom.
    High,
    /// The level is close to the ceiling of the output.
    Critical,
}

/// The length of one tick of the studio, in seconds.
///
/// The tick interval is the one the studio runs on; the decay of the
/// peak hold is measured with it, so that the meter falls at the same
/// speed whatever the machine does.
pub fn tick_seconds() -> f32 {
    TICK_INTERVAL.as_secs_f32()
}

/// The level of a linear amplitude in dBFS.
///
/// The value is clamped to the range of the meter and rounded to a tenth
/// of a decibel, so that the readout of the interface and the arithmetic
/// of the meter never disagree.
pub fn linear_to_dbfs(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 0.0 {
        return METER_FLOOR_DBFS;
    }

    let decibels = 20.0 * linear.log10();
    let clamped = decibels.clamp(METER_FLOOR_DBFS, 0.0);

    (clamped * 10.0).round() / 10.0
}

/// The linear amplitude of a level in dBFS.
///
/// The floor of the meter is a limit of the display and not of the
/// signal: `-60` dBFS is the quietest amplitude the meter names.
pub fn dbfs_to_linear(decibels: f32) -> f32 {
    if !decibels.is_finite() {
        return 0.0;
    }

    10.0_f32.powf(decibels.clamp(METER_FLOOR_DBFS, 0.0) / 20.0)
}

/// The level from which the limiter of the engine works, as a linear
/// amplitude.
///
/// The threshold is named in decibels and turned into an amplitude, so
/// that the two numbers of the limiter cannot disagree.
pub fn limiter_threshold_linear() -> f32 {
    dbfs_to_linear(LIMITER_THRESHOLD_DBFS)
}

/// True when the limiter of the engine holds the peak back.
///
/// The peak is the larger of the two channel peaks, as a linear
/// amplitude.
pub fn is_limiter_active(peak: f32) -> bool {
    peak.is_finite() && peak >= limiter_threshold_linear()
}

/// True when the output of the master reaches `0` dBFS.
///
/// The limiter of the engine holds the output below that level, so the
/// indicator names a signal that the limiter did not catch.
pub fn is_clipping(peak: f32) -> bool {
    peak.is_finite() && peak >= 1.0
}

/// The part of the bar a level fills.
///
/// The scale of the bar is stretched in its quiet part, so the value is
/// not the ratio of the decibels.
pub fn meter_fraction(decibels: f32) -> f32 {
    let decibels = if decibels.is_finite() {
        decibels.clamp(METER_FLOOR_DBFS, 0.0)
    } else {
        METER_FLOOR_DBFS
    };

    for window in METER_SCALE.windows(2) {
        let (start_db, start_fraction) = window[0];
        let (end_db, end_fraction) = window[1];

        if decibels <= end_db {
            let span = end_db - start_db;
            let position = if span > 0.0 {
                (decibels - start_db) / span
            } else {
                0.0
            };

            return (start_fraction + position * (end_fraction - start_fraction)).clamp(0.0, 1.0);
        }
    }

    1.0
}

/// The zone of the scale a level lies in.
///
/// The zone decides the colour of the bar: the meter is green while
/// there is headroom, amber when the level is high and red close to the
/// ceiling.
pub fn meter_zone(decibels: f32) -> MeterZone {
    if !decibels.is_finite() || decibels <= METER_AMBER_DBFS {
        MeterZone::Normal
    } else if decibels <= METER_RED_DBFS {
        MeterZone::High
    } else {
        MeterZone::Critical
    }
}

/// The held peak after the next tick of the studio.
///
/// The peak follows the signal as long as the signal is louder.  When
/// the signal falls below the held peak, the peak is kept for
/// [`PEAK_HOLD_SECONDS`] and then falls at
/// [`PEAK_HOLD_DECAY_DB_PER_SECOND`]; it never falls below the level
/// that the signal has at that moment.
///
/// The result is the held peak and the number of seconds it has been
/// held, in that order.
pub fn peak_hold_next(hold: f32, age: f32, current: f32, elapsed_seconds: f32) -> (f32, f32) {
    let hold = if hold.is_finite() { hold.max(0.0) } else { 0.0 };
    let current = if current.is_finite() {
        current.max(0.0)
    } else {
        0.0
    };

    if current >= hold {
        return (current, 0.0);
    }

    let elapsed = if elapsed_seconds.is_finite() {
        elapsed_seconds.max(0.0)
    } else {
        0.0
    };
    let age = age.max(0.0) + elapsed;

    // The peak is kept for a moment before it falls, so that a short
    // transient stays visible in the meter.
    let falling = (age - PEAK_HOLD_SECONDS).max(0.0);
    let decay = PEAK_HOLD_DECAY_DB_PER_SECOND * falling;
    let decayed = hold * 10.0_f32.powf(-decay / 20.0);

    (decayed.max(current), age)
}

impl DjState {
    /// Move the held peak of the master output forward.
    ///
    /// The tick of the studio calls this every 33 ms: the held peak
    /// follows the level of the master and falls slowly when the level
    /// falls below it.
    pub(super) fn refresh_master_peak_hold(&mut self) {
        let peak = self.mixer.master_levels.peak();
        let (hold, age) = peak_hold_next(
            self.mixer.master_peak_hold,
            self.mixer.master_peak_hold_age,
            peak,
            tick_seconds(),
        );

        self.mixer.master_peak_hold = hold;
        self.mixer.master_peak_hold_age = age;
    }
}
