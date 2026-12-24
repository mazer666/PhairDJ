// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/time_display.rs — the settings of the time readout of a deck.
//!
//! Two numbers matter to a DJ while a track plays:
//!
//!   * the time that is left, because a track that ends too early is dead
//!     air in the room;
//!   * the elapsed time, because a DJ who cues a track in the middle of it
//!     wants to know where the track stands.
//!
//! The deck starts with the remaining time and switches to the elapsed time
//! when the DJ clicks on the readout.  The mode is a setting of the user,
//! so the next start of PhairDJ begins in the mode the DJ chose last.
//!
//! The threshold of the warning about the end of a track is a setting as
//! well: the last half minute of a track is long enough to mix the next
//! one in and short enough not to be missed, but a DJ who plays long
//! intros raises it and a DJ who plays short radio edits lowers it.
//!
//! The defaults are the shipped ones of `config/defaults.toml`; a user
//! file without these keys keeps them (see the serde defaults of
//! [`super::UiSettings`]).

use super::UiSettings;

/// The number of seconds before the end of a track in which the deck warns.
///
/// The warning is the last half minute of a track: long enough to mix the
/// next one in, short enough not to be missed.  A track that is shorter
/// than the warning itself is not marked — it ends before the DJ could
/// react to it.
pub const ENDING_SOON_SECONDS_DEFAULT: f32 = 30.0;

/// The shortest warning the deck accepts, in seconds.
pub const ENDING_SOON_SECONDS_MIN: f32 = 5.0;

/// The longest warning the deck accepts, in seconds.
pub const ENDING_SOON_SECONDS_MAX: f32 = 120.0;

/// The mode a deck starts with: the time that is left is shown.
///
/// The remaining time is what a DJ mixes with; the elapsed time is the
/// second choice, and the DJ switches to it with a click.
pub const TIME_REMAINING_BY_DEFAULT: bool = true;

/// Brings a warning threshold into the range the deck accepts.
///
/// A value that is not a number (NaN) becomes the default: the studio
/// must never calculate with a broken threshold.
pub fn clamp_ending_soon_seconds(seconds: f32) -> f32 {
    if !seconds.is_finite() {
        return ENDING_SOON_SECONDS_DEFAULT;
    }
    seconds.clamp(ENDING_SOON_SECONDS_MIN, ENDING_SOON_SECONDS_MAX)
}

impl UiSettings {
    /// The number of seconds before the end of a track in which the deck
    /// warns.
    ///
    /// The value of the settings is brought into the accepted range, so
    /// that a hand-edited user file cannot make the studio warn in the
    /// middle of a track.
    pub fn ending_soon_seconds(&self) -> f32 {
        clamp_ending_soon_seconds(self.ending_soon_seconds)
    }

    /// The mode the time readout of a deck starts with.
    ///
    /// `true` means the time that is left is shown, `false` the time that
    /// ran.  The value of the settings is the mode of the last session of
    /// the user.
    pub fn time_remaining_mode(&self) -> bool {
        self.time_remaining_mode
    }
}
