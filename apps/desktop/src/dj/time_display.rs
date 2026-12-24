// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/time_display.rs — the time of a deck: what is left and what ran.
//!
//! Two numbers matter to a DJ while a track plays:
//!
//!   * the remaining time, because a track that ends too early is dead
//!     air in the room;
//!   * the elapsed time, because a DJ who cues a track in the middle
//!     of it wants to know where the track stands.
//!
//! The deck shows the remaining time by default and the elapsed time
//! after a click on the readout.  The mode belongs to the deck, so the
//! two decks can show different numbers at the same time.
//!
//! The last thirty seconds of a track are marked: the readout wears the
//! danger colour of the token set, so the DJ sees the end of the track
//! before the room hears it.
//!
//! The functions are pure: they read the deck and the sample rate and
//! return the numbers.  The interface and the tests read them the same
//! way.

use super::types::DeckState;
use super::{deck_label, DjState};

/// The text a deck shows when it does not know the length of its track.
pub const UNKNOWN_TIME: &str = "--:--";

/// The mode a deck starts with: the time that is left is shown.
///
/// The remaining time is what a DJ mixes with; the elapsed time is the
/// second choice, and the DJ switches to it with a click.
pub const TIME_REMAINING_BY_DEFAULT: bool = true;

/// The number of seconds before the end of a track in which the deck warns.
///
/// The warning is the last half minute of a track: long enough to mix
/// the next one in, short enough not to be missed.  A track that is
/// shorter than the warning itself is not marked — it ends before the
/// DJ could react to it.
pub const ENDING_SOON_SECONDS: f32 = 30.0;

/// The time the deck has been playing, in seconds.
pub fn elapsed_seconds(deck: &DeckState, sample_rate: u32) -> f32 {
    if sample_rate == 0 {
        return 0.0;
    }

    deck.position_frames as f32 / sample_rate as f32
}

/// The time that is left on the deck, in seconds.
///
/// The answer is never negative: a playhead that lies behind the end of
/// the track has no time left, not a debt.
pub fn remaining_seconds(deck: &DeckState, sample_rate: u32) -> f32 {
    if sample_rate == 0 {
        return 0.0;
    }

    let duration = deck.total_frames as f32 / sample_rate as f32;

    (duration - elapsed_seconds(deck, sample_rate)).max(0.0)
}

/// The time of a deck as the interface shows it.
///
/// The remaining time wears a minus in front of it, so the DJ can read
/// the two numbers apart at a glance.  A deck without a known length
/// shows [`UNKNOWN_TIME`].
pub fn time_label(deck: &DeckState, sample_rate: u32) -> String {
    if sample_rate == 0 || deck.total_frames == 0 {
        return UNKNOWN_TIME.to_string();
    }

    if deck.time_remaining_mode {
        format!("-{}", format_duration(remaining_seconds(deck, sample_rate)))
    } else {
        format_duration(elapsed_seconds(deck, sample_rate))
    }
}

/// True when the track on the deck is about to end.
///
/// The answer is true while the deck plays, when the track lasts longer
/// than the warning itself and when no more than
/// [`ENDING_SOON_SECONDS`] are left.
pub fn is_ending_soon(deck: &DeckState, sample_rate: u32) -> bool {
    if !deck.playing || sample_rate == 0 {
        return false;
    }

    let duration = deck.total_frames as f32 / sample_rate as f32;

    duration > ENDING_SOON_SECONDS && remaining_seconds(deck, sample_rate) <= ENDING_SOON_SECONDS
}

/// A duration as minutes and seconds.
///
/// The counter counts whole seconds and never rounds up: a remaining
/// time of 29.9 seconds is shown as 00:29, so the number on the
/// display is never larger than the time that is really left.
pub fn format_duration(seconds: f32) -> String {
    let total = seconds.floor().max(0.0) as u64;

    format!("{:02}:{:02}", total / 60, total % 60)
}

impl DjState {
    /// Switch the time readout of a deck between the remaining and the
    /// elapsed time.
    ///
    /// The mode belongs to the deck: the DJ can watch the remaining
    /// time of the deck he mixes into and the elapsed time of the deck
    /// he cues.  A deck that does not exist changes nothing.
    pub(super) fn toggle_time_display(&mut self, deck: u32) {
        let Some(slot) = self.deck_at(deck as usize) else {
            return;
        };

        let remaining = !slot.time_remaining_mode;

        if let Some(slot) = self.deck_mut(deck) {
            slot.time_remaining_mode = remaining;
        }

        self.notice = Some(if remaining {
            format!(
                "The time of deck {} shows the time that is left.",
                deck_label(deck)
            )
        } else {
            format!(
                "The time of deck {} shows the time that ran.",
                deck_label(deck)
            )
        });
    }
}
