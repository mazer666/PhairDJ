// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/meters.rs — the numbers behind the level meter of the master.
//!
//! The meter of the master shows what the engine measures at the output:
//! two bars, the peak that was held, the state of the limiter and the
//! clip that was latched.  The arithmetic behind that lives here, away
//! from the engine and away from the interface, so that it can be
//! tested without a device and without a window.
//!
//! The rules of the meter:
//!
//!   * a level is shown in dBFS between the floor of the scale and
//!     `0` dBFS; a level under the floor is shown as the floor, because
//!     a meter that reads `-120` dBFS tells the DJ nothing;
//!   * the scale of the bar is not linear in the decibels: the quiet
//!     part of the scale is stretched, so a track that plays at
//!     `-20` dBFS does not look like a track that plays at full power;
//!   * the peak hold keeps a peak for a moment and then falls slowly,
//!     so a short transient stays visible;
//!   * the limiter of the engine is announced from its threshold, which
//!     is the level from which the engine has to hold the peak back;
//!   * a peak that reaches `0` dBFS is a clip: the clip latch keeps it
//!     visible for a while, so a DJ does not miss it between two
//!     tracks.
//!
//! Every channel of the studio has a latch of its own: the clip of a
//! deck is counted and kept visible the same way as the clip of the
//! master output, so the strip of a deck can show a peak that reached
//! the full scale.
//!
//! Every channel holds a peak of its own as well: the held peak of a
//! deck uses the same helper and the same time of the peak hold as the
//! master, so the meter of a channel and the meter of the master never
//! disagree about how long a peak stays visible.
//!
//! The two channels of a deck hold their peak apart: the left channel
//! and the right channel of a deck carry two markers of their own, and
//! each of them follows its own channel.  A peak in the left channel
//! never lifts the marker of the right one.
//!
//! The two channels of the master output hold their peak apart in the
//! same way: the meter of the master shows a marker for the left
//! channel and one for the right channel, and the readout names the
//! louder of the two.
//!
//! The two channels of the master output count their clips apart as
//! well: a peak that reaches the full scale in the left channel latches
//! the left side of the badge of the master and never the right one.
//!
//! The two channels of a deck count their clips apart in the same way:
//! a peak in the left channel of a deck latches the left side of the
//! badge of that deck and never the right one.  Every latch of the
//! studio — the two channels of the master and the two channels of every
//! deck — works with the same helper, so they can never disagree about
//! what a clip is.
//!
//! The four numbers that describe this behaviour are settings of the
//! user and live in [`phairdj_core::config::MeterSettings`]; the studio
//! carries no second copy of them.

use phairdj_core::config::MeterSettings;

use super::{DjState, DECK_COUNT};

pub use phairdj_core::config::{
    CLIP_THRESHOLD_DBFS, METER_AMBER_DBFS, METER_RED_DBFS, METER_SCALE_LABELS,
};

/// How fast the peak hold falls, in dB per second.
///
/// The fall is slower than the decay of the meter of the engine, so the
/// held peak outlives the level that produced it.
pub const PEAK_HOLD_DECAY_DB_PER_SECOND: f32 = 12.0;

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
/// peak hold and the latch of a clip are measured with it, so that the
/// meter falls at the same speed whatever the machine does.
///
/// The interval comes from the settings of the user: a studio that
/// ticks slower falls slower, and the meter never disagrees with the
/// clock that drives it.
pub fn tick_seconds(interval: std::time::Duration) -> f32 {
    interval.as_secs_f32()
}

impl DjState {
    /// The length of one tick of the studio, in seconds.
    pub(super) fn tick_seconds(&self) -> f32 {
        tick_seconds(self.tick_interval)
    }

    /// The interval of the tick of the studio.
    pub fn tick_interval(&self) -> std::time::Duration {
        self.tick_interval
    }

    /// Take the interval of the tick of the studio.
    ///
    /// The start-up of the application calls this with the setting of
    /// the user, so that the clock of the studio and the decay of the
    /// meters run on the same pace.
    pub fn set_tick_interval(&mut self, interval: std::time::Duration) {
        self.tick_interval = interval;
    }
}

/// The level of a linear amplitude in dBFS.
///
/// The value is clamped to the range of the meter and rounded to a tenth
/// of a decibel, so that the readout of the interface and the arithmetic
/// of the meter never disagree.
pub fn linear_to_dbfs(linear: f32, meter: &MeterSettings) -> f32 {
    if !linear.is_finite() || linear <= 0.0 {
        return meter.meter_floor_dbfs;
    }

    let decibels = 20.0 * linear.log10();
    let clamped = decibels.clamp(meter.meter_floor_dbfs, 0.0);

    (clamped * 10.0).round() / 10.0
}

/// The linear amplitude of a level in dBFS.
///
/// The floor of the meter is a limit of the display and not of the
/// signal: the floor is the quietest amplitude the meter names.
pub fn dbfs_to_linear(decibels: f32, meter: &MeterSettings) -> f32 {
    if !decibels.is_finite() {
        return 0.0;
    }

    10.0_f32.powf(decibels.clamp(meter.meter_floor_dbfs, 0.0) / 20.0)
}

/// The level from which the limiter of the engine works, as a linear
/// amplitude.
///
/// The threshold is named in decibels and turned into an amplitude, so
/// that the two numbers of the limiter cannot disagree.
pub fn limiter_threshold_linear(meter: &MeterSettings) -> f32 {
    dbfs_to_linear(meter.limiter_threshold_dbfs, meter)
}

/// True when the limiter of the engine holds the peak back.
///
/// The peak is the larger of the two channel peaks, as a linear
/// amplitude.
pub fn is_limiter_active(peak: f32, meter: &MeterSettings) -> bool {
    peak.is_finite() && peak >= limiter_threshold_linear(meter)
}

/// True when the output of the master reaches `0` dBFS.
///
/// The limiter of the engine holds the output below that level, so the
/// indicator names a signal that the limiter did not catch.
pub fn is_clipping(peak: f32, meter: &MeterSettings) -> bool {
    peak.is_finite() && peak >= dbfs_to_linear(CLIP_THRESHOLD_DBFS, meter)
}

/// The points of the scale of the bar, in dBFS and in percent of the bar.
///
/// The quiet part of the scale takes half of the bar, so a signal that
/// plays at `-24` dBFS is still clearly visible.  The first point of the
/// scale is the floor the meter shows.
fn meter_scale(meter: &MeterSettings) -> [(f32, f32); 5] {
    [
        (meter.meter_floor_dbfs, 0.0),
        (-24.0, 0.50),
        (-12.0, 0.75),
        (-6.0, 0.90),
        (0.0, 1.0),
    ]
}

/// The part of the bar a level fills.
///
/// The scale of the bar is stretched in its quiet part, so the value is
/// not the ratio of the decibels.
pub fn meter_fraction(decibels: f32, meter: &MeterSettings) -> f32 {
    let decibels = if decibels.is_finite() {
        decibels.clamp(meter.meter_floor_dbfs, 0.0)
    } else {
        meter.meter_floor_dbfs
    };

    for window in meter_scale(meter).windows(2) {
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

/// The label of a point of the scale, as the meter writes it.
///
/// The labels are short on purpose: they stand under a bar that is only
/// a few pixels wide.
pub fn scale_label(decibels: f32) -> String {
    if decibels == 0.0 {
        return "0".to_string();
    }

    format!("{decibels:.0}")
}

/// The label of the badge of a clip.
///
/// The badge names the side that reached the full scale: `CLIP L×3`
/// stands for three clips in the left channel, `CLIP R×2` for two in the
/// right one and `CLIP L×3 R×2` for both.  A side that never clipped is
/// left out, so the badge stays as short as the DJ needs it.
///
/// The master output and the channel strips of the decks share this
/// helper, so the two badges can never disagree about the wording.
pub fn clip_badge_label(events: [u32; 2]) -> String {
    match events {
        [0, 0] => "CLIP".to_string(),
        [left, 0] => format!("CLIP L×{left}"),
        [0, right] => format!("CLIP R×{right}"),
        [left, right] => format!("CLIP L×{left} R×{right}"),
    }
}

/// The held peak after the next tick of the studio.
///
/// The peak follows the signal as long as the signal is louder.  When
/// the signal falls below the held peak, the peak is kept for
/// `hold_seconds` and then falls at
/// [`PEAK_HOLD_DECAY_DB_PER_SECOND`]; it never falls below the level
/// that the signal has at that moment.
///
/// The result is the held peak and the number of seconds it has been
/// held, in that order.
pub fn peak_hold_next(
    hold: f32,
    age: f32,
    current: f32,
    elapsed_seconds: f32,
    hold_seconds: f32,
) -> (f32, f32) {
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
    let falling = (age - hold_seconds.max(0.0)).max(0.0);
    let decay = PEAK_HOLD_DECAY_DB_PER_SECOND * falling;
    let decayed = hold * 10.0_f32.powf(-decay / 20.0);

    (decayed.max(current), age)
}

/// The clip latch of one channel after the next tick of the studio.
///
/// The latch is the same for every channel of the studio: the master
/// output counts its two channels apart, and a deck counts the peak of
/// its own strip.  The helper holds the rule in one place:
///
///   * a peak at or above full scale is a clip;
///   * a clip is counted once per passage over full scale, not once per
///     tick: a peak that lasts ten ticks is one clip;
///   * while the signal clips the latch stands at the full latch time,
///     and when the signal is quiet again the latch falls with the tick
///     until it reaches zero.
///
/// The latch, the counter and the flag of the channel are moved in
/// place; the caller decides which channel of the studio it drives.
pub fn clip_latch_next(
    latch: &mut f32,
    active: &mut bool,
    events: &mut u32,
    peak: f32,
    meter: &MeterSettings,
    elapsed_seconds: f32,
) {
    if is_clipping(peak, meter) {
        if !*active {
            *events = events.saturating_add(1);
            *active = true;
        }

        *latch = meter.clip_latch_seconds;
    } else {
        *active = false;
        *latch = (*latch - elapsed_seconds).max(0.0);
    }
}

impl DjState {
    /// The settings of the level meter of the master.
    ///
    /// The settings come from the settings of the user: the floor of
    /// the scale, the threshold of the limiter, the time of the peak
    /// hold and the time of the clip latch.
    #[allow(dead_code)]
    pub fn meter_settings(&self) -> &MeterSettings {
        &self.mixer.meter
    }

    /// Set the settings of the level meter of the master.
    ///
    /// The start-up of the application calls this with the settings of
    /// the user, so that the meter and the settings panel agree with
    /// each other.
    pub fn set_meter_settings(&mut self, meter: MeterSettings) {
        self.mixer.meter = meter;
    }

    /// Move the held peak of the master output forward.
    ///
    /// The tick of the studio calls this every 33 ms: the held peak
    /// follows the level of the master and falls slowly when the level
    /// falls below it.
    ///
    /// The left and the right channel hold their peak apart: the two
    /// markers of the meter of the master follow their own channel, so
    /// a peak in the left channel never lifts the marker of the right
    /// one, and a quiet channel never lets the marker of the other one
    /// fall.  The arithmetic is the one of the channel strips — the same
    /// helper, the same decay and the same time of the peak hold from
    /// the settings of the user.
    pub(super) fn refresh_master_peak_hold(&mut self) {
        let hold_seconds = self.mixer.meter.peak_hold_seconds;
        let channels = [
            self.mixer.master_levels.left,
            self.mixer.master_levels.right,
        ];

        for channel in 0..channels.len() {
            let (hold, age) = peak_hold_next(
                self.mixer.master_peak_hold[channel],
                self.mixer.master_peak_hold_age[channel],
                channels[channel],
                self.tick_seconds(),
                hold_seconds,
            );

            self.mixer.master_peak_hold[channel] = hold;
            self.mixer.master_peak_hold_age[channel] = age;
        }
    }

    /// Move the clip latch of the master output forward.
    ///
    /// A peak that reaches `0` dBFS is a clip.  The clip is counted once
    /// per passage over full scale — a peak that lasts ten ticks is one
    /// clip — and the latch keeps it visible for the time the user
    /// configured, so the DJ notices it between two tracks.
    ///
    /// The left and the right channel count their clips apart: a peak in
    /// the left channel never latches the badge of the right one, and the
    /// right channel never counts a clip of the left one.  Both channels
    /// work with the same helper, so the meter of the master and the
    /// strips of the decks can never disagree about what a clip is.
    pub(super) fn refresh_clip_latch(&mut self) {
        let meter = self.mixer.meter;
        let elapsed = self.tick_seconds();
        let peaks = [
            self.mixer.master_levels.left,
            self.mixer.master_levels.right,
        ];

        for channel in 0..peaks.len() {
            clip_latch_next(
                &mut self.mixer.clip_latch_remaining[channel],
                &mut self.mixer.clip_active[channel],
                &mut self.mixer.clip_events[channel],
                peaks[channel],
                &meter,
                elapsed,
            );
        }
    }

    /// Reset the clip latch of the master output.
    ///
    /// The DJ acknowledges a clip with a click on the badge of the meter:
    /// the badge goes dark and the counter starts at zero again.  The
    /// click clears both channels — the badge shows one latch, so the
    /// acknowledgement covers the left and the right channel alike.
    pub fn reset_clip_latch(&mut self) {
        for channel in 0..2 {
            self.mixer.clip_latch_remaining[channel] = 0.0;
            self.mixer.clip_events[channel] = 0;
            self.mixer.clip_active[channel] = false;
        }
    }

    /// The number of seconds the clip of a channel of the master stays
    /// visible.
    ///
    /// The value is zero when no clip of that channel is latched.  The
    /// first channel is the left one, the second one the right one.
    pub fn master_clip_latch_remaining(&self, channel: usize) -> f32 {
        self.mixer
            .clip_latch_remaining
            .get(channel)
            .copied()
            .unwrap_or(0.0)
    }

    /// The number of clips a channel of the master had since the last
    /// reset.
    ///
    /// One clip is one passage over full scale of that channel.  The
    /// first channel is the left one, the second one the right one.
    pub fn master_clip_events(&self, channel: usize) -> u32 {
        self.mixer.clip_events.get(channel).copied().unwrap_or(0)
    }

    /// Move the held peak of every channel forward.
    ///
    /// Every channel of the studio holds a peak of its own: the tick of
    /// the studio calls this every 33 ms, and the held peak follows the
    /// level of the channel and falls slowly when the level falls below
    /// it.  The arithmetic is the one of the master output — the same
    /// helper, the same decay and the same time of the peak hold from
    /// the settings of the user — so a channel and the master can never
    /// disagree about how a peak is held.
    ///
    /// The left and the right channel of a deck hold their peak apart:
    /// the two markers of the meter of the deck follow their own
    /// channel, so a peak in the left channel never lifts the marker of
    /// the right one, and a quiet channel never lets the marker of the
    /// other one fall.
    pub(super) fn refresh_channel_peak_hold(&mut self) {
        let hold_seconds = self.mixer.meter.peak_hold_seconds;

        for index in 0..DECK_COUNT {
            let levels = self.decks[index].levels;
            let channels = [levels.left, levels.right];

            for channel in 0..channels.len() {
                let (hold, age) = peak_hold_next(
                    self.mixer.channel_peak_hold[index][channel],
                    self.mixer.channel_peak_hold_age[index][channel],
                    channels[channel],
                    self.tick_seconds(),
                    hold_seconds,
                );

                self.mixer.channel_peak_hold[index][channel] = hold;
                self.mixer.channel_peak_hold_age[index][channel] = age;
            }
        }
    }

    /// Move the clip latch of the channel strips forward.
    ///
    /// Every channel of the studio has its own latch: a peak of a deck
    /// that reaches the full scale is counted once per passage over full
    /// scale and stays visible for the time the user configured, exactly
    /// like the clip of the master output.  The strips and the master
    /// work with the same helper, so they can never disagree about what
    /// a clip is and how long it stays visible.
    ///
    /// The left and the right channel of a deck count their clips apart:
    /// a peak in the left channel never latches the right side of the
    /// badge of the deck and the right channel never counts a clip of
    /// the left one.  Both sides work with the same helper, so the
    /// meter of a deck and the meter of the master can never disagree
    /// about what a clip is.
    pub(super) fn refresh_channel_clip_latch(&mut self) {
        let meter = self.mixer.meter;
        let elapsed = self.tick_seconds();

        for index in 0..DECK_COUNT {
            let levels = self.decks[index].levels;
            let peaks = [levels.left, levels.right];

            for side in 0..peaks.len() {
                clip_latch_next(
                    &mut self.mixer.channel_clip_latch[index][side],
                    &mut self.mixer.channel_clip_active[index][side],
                    &mut self.mixer.channel_clip_events[index][side],
                    peaks[side],
                    &meter,
                    elapsed,
                );
            }
        }
    }

    /// Reset the clip latch of the channel strip of a deck.
    ///
    /// The DJ acknowledges a clip of a deck with a click on the badge of
    /// the strip: the badge goes dark and the counter of the deck starts
    /// at zero again.  The click covers both channels of the deck — the
    /// badge shows one latch — and leaves the other deck alone.  A deck
    /// that does not exist is ignored.
    pub fn reset_deck_clip_latch(&mut self, deck: usize) {
        if deck >= DECK_COUNT {
            return;
        }

        for side in 0..2 {
            self.mixer.channel_clip_latch[deck][side] = 0.0;
            self.mixer.channel_clip_events[deck][side] = 0;
            self.mixer.channel_clip_active[deck][side] = false;
        }
    }

    /// The number of seconds the clips of the channels of a deck stay
    /// visible.
    ///
    /// The first entry belongs to the left channel of the deck, the
    /// second one to the right channel.  A value is zero when no clip of
    /// that channel is latched.
    pub fn deck_clip_latch_remaining(&self, deck: usize) -> [f32; 2] {
        self.mixer
            .channel_clip_latch
            .get(deck)
            .copied()
            .unwrap_or([0.0; 2])
    }

    /// The number of clips the channels of a deck had since the last
    /// reset.
    ///
    /// The first entry belongs to the left channel of the deck, the
    /// second one to the right channel.  One clip is one passage over
    /// full scale of that channel.
    pub fn deck_clip_events(&self, deck: usize) -> [u32; 2] {
        self.mixer
            .channel_clip_events
            .get(deck)
            .copied()
            .unwrap_or([0; 2])
    }
}
