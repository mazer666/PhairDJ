// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/auto_gain.rs — the loudness based auto gain of the decks.
//!
//! The auto gain brings a track to the target loudness of the user: it
//! measures the track and moves the channel trim of the deck, so that
//! two tracks that were mastered differently play at the same level.
//!
//! The rules of the auto gain:
//!
//!   * a track that was never measured keeps the trim of the deck: the
//!     auto gain never guesses a level;
//!   * the peak of the track limits the gain, so the headroom the user
//!     configured is never crossed;
//!   * the auto gain moves the trim when a track is loaded and when the
//!     user asks for it with the AUTO button of the mixer strip.

use phairdj_core::config::AutoGainSettings;

use super::{DjState, DECK_A, DECK_B};

impl DjState {
    /// Take the auto gain settings of the user over.
    ///
    /// The application calls this when the settings are written, so that
    /// the studio works with the target loudness the user chose.
    pub fn set_auto_gain_settings(&mut self, settings: &AutoGainSettings) {
        set_auto_gain_settings(self, settings);
    }
}

/// The name of a deck, as the notice of the studio shows it.
fn deck_name(deck: u32) -> &'static str {
    match deck {
        DECK_A => "Deck A",
        DECK_B => "Deck B",
        _ => "The deck",
    }
}

/// Take the auto gain settings of the user over.
///
/// The settings decide whether the auto gain moves the trim of a deck
/// when a track is loaded, which loudness it aims at and how much
/// headroom it leaves.
pub(super) fn set_auto_gain_settings(state: &mut DjState, settings: &AutoGainSettings) {
    state.auto_gain = *settings;
}

/// The gain the auto gain would apply to the track on the deck.
///
/// `None` means the track was never measured: the trim of the deck
/// stays as it is.
pub(super) fn matching_gain(state: &DjState, deck: u32) -> Option<f32> {
    let slot = state.deck_at(deck as usize)?;
    slot.loudness.matching_gain(&state.auto_gain)
}

/// Apply the auto gain to the deck.
///
/// The trim of the deck is moved to the gain that brings the track to
/// the target loudness.  A deck without a measurement keeps its trim.
///
/// The gain that was applied is returned, so the caller can tell the
/// user what happened.
pub(super) fn apply_auto_gain(state: &mut DjState, deck: u32) -> Option<f32> {
    let gain = matching_gain(state, deck)?;

    state.set_trim(deck, gain);
    Some(gain)
}

/// The notice that tells the user what the auto gain did.
///
/// The notice names the deck and the gain, so the DJ knows that the
/// level of the channel was changed and not the level of the track.
pub(super) fn auto_gain_notice(deck: u32, gain: f32) -> String {
    let decibels = 20.0 * gain.log10();

    format!(
        "{} was matched to the target loudness ({:+.1} dB).",
        deck_name(deck),
        decibels
    )
}

/// The notice that tells the user that the deck cannot be matched.
///
/// The track of the deck was never analysed, so there is no level to
/// match to the target.
pub(super) fn no_measurement_notice(deck: u32) -> String {
    format!(
        "{} holds no measured loudness yet — analyse the track first.",
        deck_name(deck)
    )
}

/// Match the track of the deck to the target loudness.
///
/// The message comes from the AUTO button of the mixer strip.  A deck
/// without a measured loudness keeps its trim and says why, so the
/// button never pretends to have done something.
pub(super) fn handle_match(state: &mut DjState, deck: u32) {
    match apply_auto_gain(state, deck) {
        Some(gain) => state.set_notice(auto_gain_notice(deck, gain)),
        None => state.set_notice(no_measurement_notice(deck)),
    }
}
