// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/trim.rs — the channel trim of a deck.
//!
//! The trim is the gain of the channel strip in front of the fader: it
//! is what a DJ reaches for when one track is too loud for the room.
//! It is a linear gain, not a decibel value, because that is what the
//! engine works with.
//!
//! The range mirrors the range of the engine
//! (`engines/phairdj-audio/native/src/engine_defaults.hpp`):
//!
//!   * `TRIM_MIN` = 0.25 — about −12 dB,
//!   * `TRIM_MAX` = 2.0  — about +6 dB,
//!   * `TRIM_DEFAULT` = 1.0 — 0 dB, the value a deck starts with.
//!
//! One concept, one name, one place: the constants, the clamp and the
//! label live here, and every other module reads them from here.

use phairdj_core::macro_channels;

use super::{deck_label, DjState, EngineCommand};

/// The channel trim a deck starts with: 1.0 is 0 dB.
pub const DEFAULT_TRIM: f32 = macro_channels::TRIM_DEFAULT;

/// The smallest channel trim a deck accepts (about −12 dB).
pub const MIN_TRIM: f32 = macro_channels::TRIM_MIN;

/// The largest channel trim a deck accepts (about +6 dB).
pub const MAX_TRIM: f32 = macro_channels::TRIM_MAX;

/// The number of decimals of the decibel label of a trim.
const TRIM_LABEL_DECIMALS: usize = 1;

/// The channel trim inside the range the engine accepts.
///
/// A trim that comes from a knob, a MIDI controller or a macro can be
/// outside the range; it is clamped here so that the interface and the
/// engine never disagree about the value.
pub fn clamp_trim(value: f32) -> f32 {
    if value.is_nan() {
        return DEFAULT_TRIM;
    }

    value.clamp(MIN_TRIM, MAX_TRIM)
}

/// The gain of a trim in decibels.
///
/// A trim of 1.0 is 0 dB, a trim of 2.0 is about +6 dB.
pub fn trim_to_db(linear: f32) -> f32 {
    20.0 * clamp_trim(linear).log10()
}

/// The label of a trim, as it is shown in the mixer strip.
///
/// The label always carries a sign, so that a channel at unity gain
/// reads `+0.0 dB` and never `0.0 dB`.
pub fn trim_label(linear: f32) -> String {
    format!(
        "{:+.decimals$} dB",
        trim_to_db(linear),
        decimals = TRIM_LABEL_DECIMALS
    )
}

impl DjState {
    /// Set the channel trim of a deck.
    ///
    /// The value is clamped into the range of the engine.  The engine
    /// is asked first and then read back: the value the interface
    /// shows is the value the engine really holds, so the two never
    /// disagree about the level of the channel.
    pub(super) fn set_trim(&mut self, deck: u32, value: f32) {
        let mut applied = clamp_trim(value);

        if let Some(engine) = self.engine.clone() {
            match engine.set_trim(deck, applied) {
                Ok(()) => {
                    applied = engine.trim(deck);
                    self.dispatched.push(EngineCommand::SetTrim {
                        deck,
                        value: applied,
                    });
                }
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.trim = applied;
        }

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_channels::trim(deck), applied);
    }

    /// Put the channel trim of a deck back to 0 dB.
    ///
    /// One click puts the channel back to the level of the room; the
    /// trim of the deck is not touched otherwise, not by a new track
    /// and not by the panic mute.
    pub(super) fn reset_trim(&mut self, index: usize) {
        if self.deck_at(index).is_none() {
            return;
        }

        let deck = index as u32;
        self.set_trim(deck, DEFAULT_TRIM);
        self.notice = Some(format!(
            "The channel trim of deck {} is 0 dB.",
            deck_label(deck)
        ));
    }
}
