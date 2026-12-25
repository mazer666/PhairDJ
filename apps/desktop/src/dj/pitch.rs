// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/pitch.rs — the range of the tempo fader of a deck.
//!
//! The tempo fader of a deck covers a range around the normal speed,
//! like the pitch fader of a turntable.  The range is a property of the
//! deck: a DJ chooses a narrow range for the fine beatmatching and a
//! wide range for the tracks that are far apart in tempo.
//!
//! Two rules hold here:
//!
//!   * the range of the fader is the only promise the interface makes;
//!     the playback speed itself is limited by the engine;
//!   * switching to a narrower range brings the playback speed back
//!     into the range, because a speed outside of the range could not
//!     be reached with the fader any more.

use super::*;

/// The range of the tempo fader of a deck.
impl DjState {
    /// Switch the range of the tempo fader of a deck to the next one.
    pub(super) fn cycle_pitch_range(&mut self, deck: u32) {
        let Some(current) = self.deck_at(deck as usize) else {
            return;
        };
        let next = next_pitch_range(current.pitch_range_pct, &self.pitch_range_options);
        self.set_pitch_range(deck, next);
    }

    /// Set the range of the tempo fader of a deck.
    ///
    /// The playback speed is brought back into the new range; the engine
    /// is told about the new speed, so the sound follows the fader.
    pub(super) fn set_pitch_range(&mut self, deck: u32, percent: f32) {
        let percent = sanitize_pitch_range(percent);
        let (min, max) = pitch_bounds(percent);
        let ratio = self.deck(deck).tempo_ratio;
        let clamped = ratio.clamp(min, max);

        if let Some(slot) = self.deck_mut(deck) {
            slot.pitch_range_pct = percent;
        }

        if (clamped - ratio).abs() > f32::EPSILON {
            // The speed left the range of the fader: the engine has to
            // follow, otherwise the sound and the fader disagree.
            self.set_tempo(deck, clamped);
        }

        self.notice = Some(format!(
            "The tempo fader of deck {} covers ±{:.0} %.",
            deck_label(deck),
            percent
        ));
    }
}

/// The bounds of the tempo fader for a range in percent.
///
/// The bounds never leave the range the engine accepts.
fn pitch_bounds(percent: f32) -> (f32, f32) {
    let half = (percent / 100.0).clamp(0.0, 1.0);
    ((1.0 - half).max(TEMPO_MIN), (1.0 + half).min(TEMPO_MAX))
}
