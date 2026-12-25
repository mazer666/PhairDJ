// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/filter.rs — the channel filter of a deck and its resonance.
//!
//! The filter of a deck has two controls: the sweep of the filter and
//! the resonance (Q) of its sections (MIXER-002).
//!
//!   * the sweep is bipolar: negative values sweep the low-pass down,
//!     positive values sweep the high-pass up, zero bypasses the filter,
//!   * the resonance says how much the filter rings around its corner
//!     frequency; it is the classic "Q" of a filter of a booth.
//!
//! The range of the resonance mirrors the range of the engine
//! (`engines/phairdj-audio/native/src/engine_defaults.hpp`):
//!
//!   * `FILTER_MIN_Q` = 0.5 — the smallest resonance,
//!   * `FILTER_MAX_Q` = 10.0 — the largest resonance,
//!   * `FILTER_DEFAULT_Q` = 0.7071 — the Butterworth value: the filter
//!     rings not at all, so it is the value a deck starts with.
//!
//! Those numbers live in `phairdj-core::macro_channels`, together with
//! the channel `deck.N.filter_resonance` that the macros of the studio
//! and the bridge of the agents drive: the studio and the bridge must
//! not disagree about the value a control accepts (PLUG-007, MACRO-008).
//!
//! One concept, one name, one place: the constants, the clamp, the label
//! and the handlers live here, and every other module reads them from
//! here.

use phairdj_core::macro_channels;

use super::{deck_label, DjState, EngineCommand};

/// The resonance a deck starts with: the Butterworth value.
///
/// The value is `1 / √2`, the resonance of a Butterworth filter, which
/// is the default of the engine
/// (`FILTER_DEFAULT_Q` in `engine_defaults.hpp`).
pub const DEFAULT_FILTER_RESONANCE: f32 = macro_channels::FILTER_RESONANCE_DEFAULT;

/// The smallest resonance the engine accepts.
pub const MIN_FILTER_RESONANCE: f32 = macro_channels::FILTER_RESONANCE_MIN;

/// The largest resonance the engine accepts.
pub const MAX_FILTER_RESONANCE: f32 = macro_channels::FILTER_RESONANCE_MAX;

/// The number of decimals of the readout of the resonance.
const RESONANCE_LABEL_DECIMALS: usize = 2;

/// The resonance inside the range the engine accepts.
///
/// A resonance that comes from a knob, a MIDI controller or a macro can
/// be outside the range; it is clamped here so that the interface and
/// the engine never disagree about the value.
pub fn clamp_filter_resonance(value: f32) -> f32 {
    if value.is_nan() {
        return DEFAULT_FILTER_RESONANCE;
    }

    value.clamp(MIN_FILTER_RESONANCE, MAX_FILTER_RESONANCE)
}

/// The label of the resonance, as it is shown next to the slider.
///
/// The label names the value the DJ knows: `Q 0.71` is a flat filter
/// that does not ring, `Q 4.50` is a filter that rings loudly around
/// its corner frequency.
pub fn filter_resonance_label(resonance: f32) -> String {
    format!(
        "Q {:.*}",
        RESONANCE_LABEL_DECIMALS,
        clamp_filter_resonance(resonance)
    )
}

impl DjState {
    /// Set the filter of a deck.
    ///
    /// The value is bipolar and is clamped into the range of the
    /// engine: −1.0 is a low-pass at the bottom of the sweep, 1.0 is a
    /// high-pass at the top of the sweep and 0.0 bypasses the filter.
    pub(super) fn set_filter(&mut self, deck: u32, value: f32) {
        let value = value.clamp(
            macro_channels::FILTER_SWEEP_MIN,
            macro_channels::FILTER_SWEEP_MAX,
        );

        if let Some(engine) = self.engine.clone() {
            match engine.set_filter(deck, value) {
                Ok(()) => self
                    .dispatched
                    .push(EngineCommand::SetFilter { deck, value }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.filter = value;
        }

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_channels::filter(deck), value);
    }

    /// Set the resonance of the filter of a deck.
    ///
    /// The value is clamped into the range the engine accepts, so that
    /// the slider, a knob of a controller and a macro all end up at the
    /// same resonance.
    pub(super) fn set_filter_resonance(&mut self, deck: u32, resonance: f32) {
        let resonance = clamp_filter_resonance(resonance);

        if let Some(engine) = self.engine.clone() {
            match engine.set_filter_resonance(deck, resonance) {
                Ok(()) => self
                    .dispatched
                    .push(EngineCommand::SetFilterResonance { deck, resonance }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.filter_resonance = resonance;
        }

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_channels::filter_resonance(deck), resonance);
    }

    /// Put the filter of a deck back into the bypass position.
    ///
    /// The reset takes the whole filter back to the state a deck
    /// starts with: the sweep is bypassed and the resonance is the
    /// Butterworth value again.  One click gives the DJ the neutral
    /// filter, without the hunt for the row of the resets.
    pub(super) fn reset_filter(&mut self, index: usize) {
        if self.deck_at(index).is_none() {
            return;
        }

        let deck = index as u32;
        self.set_filter(deck, 0.0);
        self.set_filter_resonance(deck, DEFAULT_FILTER_RESONANCE);

        self.notice = Some(format!(
            "The filter of deck {} is bypassed and its resonance is back at the default.",
            deck_label(deck)
        ));
    }

    /// Put the resonance of the filter of a deck back to the default.
    ///
    /// The sweep of the filter is not touched: only the resonance goes
    /// back to the Butterworth value.
    pub(super) fn reset_filter_resonance(&mut self, index: usize) {
        if self.deck_at(index).is_none() {
            return;
        }

        let deck = index as u32;
        self.set_filter_resonance(deck, DEFAULT_FILTER_RESONANCE);

        self.notice = Some(format!(
            "The resonance of the filter of deck {} is back at the default.",
            deck_label(deck)
        ));
    }
}
