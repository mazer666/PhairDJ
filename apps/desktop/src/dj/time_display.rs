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
//! two decks can show different numbers at the same time.  The mode a
//! deck starts with comes from the settings of the user.
//!
//! The last seconds of a track are marked: the readout wears the danger
//! colour of the token set, and the mixer shows an alert that names the
//! deck that ends soon.  The threshold of the warning is a setting of the
//! user (see `phairdj_core::config::time_display`).
//!
//! The functions are pure: they read the deck, the sample rate and the
//! threshold and return the numbers.  The interface and the tests read
//! them the same way.

use super::types::DeckState;
use super::{deck_label, DjState};

/// The text a deck shows when it does not know the length of its track.
pub const UNKNOWN_TIME: &str = "--:--";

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
/// `ending_soon_seconds` are left.  The threshold is the one of the
/// settings of the user; the caller passes it, so the function stays
/// pure.
pub fn is_ending_soon(deck: &DeckState, sample_rate: u32, ending_soon_seconds: f32) -> bool {
    if !deck.playing || sample_rate == 0 {
        return false;
    }

    let duration = deck.total_frames as f32 / sample_rate as f32;

    duration > ending_soon_seconds && remaining_seconds(deck, sample_rate) <= ending_soon_seconds
}

/// The text of the alert about a deck whose track ends soon.
///
/// The alert names the deck and the time that is left, so the DJ knows
/// which track has to be cued: "DECK A ENDS IN 14s".  The number of
/// seconds is rounded to the nearest second; the alert is a warning, not
/// a clock.
pub fn ending_alert_text(deck: u32, remaining_seconds: f32) -> String {
    format!(
        "DECK {} ENDS IN {}s",
        deck_label(deck),
        remaining_seconds.round().max(0.0) as u32
    )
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

    /// The number of seconds before the end of a track in which the
    /// studio warns.
    ///
    /// The threshold comes from the settings of the user; the studio
    /// never carries a second copy of it.
    #[allow(dead_code)]
    pub fn ending_soon_seconds(&self) -> f32 {
        self.ending_soon_seconds
    }

    /// Set the threshold of the warning about the end of a track.
    ///
    /// The value is brought into the range the studio accepts, so that a
    /// broken number cannot make the studio warn in the middle of a
    /// track.
    pub fn set_ending_soon_seconds(&mut self, seconds: f32) {
        self.ending_soon_seconds = phairdj_core::config::clamp_ending_soon_seconds(seconds);
    }

    /// The mode the readouts of the decks start with.
    ///
    /// The mode comes from the settings of the user: `true` shows the
    /// time that is left, `false` the time that ran.  Both decks start
    /// in this mode; the DJ can switch a deck away from it afterwards.
    pub fn set_time_remaining_mode(&mut self, remaining: bool) {
        for deck in &mut self.decks {
            deck.time_remaining_mode = remaining;
        }
    }

    /// True when the track on the deck ends soon.
    ///
    /// The answer uses the threshold of the studio, so the readout of
    /// the deck and the alert of the mixer agree with each other.
    pub fn deck_is_ending_soon(&self, deck: u32) -> bool {
        is_ending_soon(self.deck(deck), self.sample_rate, self.ending_soon_seconds)
    }

    /// The text of the alert about a deck whose track ends soon.
    ///
    /// The answer is `None` when the deck does not end soon; the mixer
    /// shows nothing then.
    pub fn ending_alert_text(&self, deck: u32) -> Option<String> {
        if !self.deck_is_ending_soon(deck) {
            return None;
        }

        Some(ending_alert_text(
            deck,
            remaining_seconds(self.deck(deck), self.sample_rate),
        ))
    }
}
