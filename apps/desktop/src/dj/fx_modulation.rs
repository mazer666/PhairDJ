// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/fx_modulation.rs — the modulated effects of a deck: the flanger
//! and the phaser.
//!
//! The two effects share their shape: a wet mix, a rate of the
//! modulation, a depth of the modulation and a feedback.  The rate and
//! the depth belong to a low frequency oscillator that sweeps the
//! delay line of the flanger and the cascade of the phaser.
//!
//! The module lives beside `fx.rs`, so that the module of the whole
//! rack stays short (`CODE-001`).  The limits of the values mirror the
//! defaults of the native engine
//! (`engines/phairdj-audio/native/src/engine_defaults.hpp`).

use phairdj_core::macro_channels;

use super::*;

// ---------------------------------------------------------------------------
// The parameters of the modulated effects
// ---------------------------------------------------------------------------

/// A parameter of the modulated effects of the rack.
///
/// The flanger and the phaser share their shape; the parameter names
/// the value that moved, so that the message of the interface carries
/// one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxParameter {
    /// The share of the flanger that is added to the dry signal.
    FlangerWet,
    /// The rate of the modulation LFO of the flanger, in hertz.
    FlangerRate,
    /// The depth of the modulation of the flanger.
    FlangerDepth,
    /// The feedback of the delay line of the flanger.
    FlangerFeedback,
    /// The share of the phaser that is added to the dry signal.
    PhaserWet,
    /// The rate of the modulation LFO of the phaser, in hertz.
    PhaserRate,
    /// The depth of the modulation of the phaser.
    PhaserDepth,
    /// The feedback of the cascade of the phaser.
    PhaserFeedback,
}

// ---------------------------------------------------------------------------
// The limits of the values
// ---------------------------------------------------------------------------

/// The lowest rate of the modulation LFO, in hertz.
pub const MODULATION_RATE_MIN_HZ: f32 = 0.05;

/// The highest rate of the modulation LFO, in hertz.
pub const MODULATION_RATE_MAX_HZ: f32 = 8.0;

/// The rate of the modulation LFO the modulated effects start with.
pub const DEFAULT_MODULATION_RATE_HZ: f32 = 0.5;

/// The largest depth of the modulation.
pub const MODULATION_DEPTH_MAX: f32 = 1.0;

/// The depth of the modulation the modulated effects start with.
pub const DEFAULT_MODULATION_DEPTH: f32 = 0.5;

/// The largest feedback of the modulated effects.
pub const MODULATION_FEEDBACK_MAX: f32 = 0.9;

/// The feedback the modulated effects start with.
pub const DEFAULT_MODULATION_FEEDBACK: f32 = 0.5;

// ---------------------------------------------------------------------------
// The handlers
// ---------------------------------------------------------------------------

impl DjState {
    /// Set a parameter of the modulated effects of a deck.
    ///
    /// The value is clamped into the range of the engine before it
    /// reaches it, so that the interface and the engine agree on what
    /// is playing.
    pub(super) fn set_fx_parameter(&mut self, deck: u32, parameter: FxParameter, value: f32) {
        match parameter {
            FxParameter::FlangerWet => self.set_fx_flanger_wet(deck, value),
            FxParameter::FlangerRate => self.set_fx_flanger_rate(deck, value),
            FxParameter::FlangerDepth => self.set_fx_flanger_depth(deck, value),
            FxParameter::FlangerFeedback => self.set_fx_flanger_feedback(deck, value),
            FxParameter::PhaserWet => self.set_fx_phaser_wet(deck, value),
            FxParameter::PhaserRate => self.set_fx_phaser_rate(deck, value),
            FxParameter::PhaserDepth => self.set_fx_phaser_depth(deck, value),
            FxParameter::PhaserFeedback => self.set_fx_phaser_feedback(deck, value),
        }
    }

    /// Set the wet mix of the flanger of a deck.
    pub(super) fn set_fx_flanger_wet(&mut self, deck: u32, value: f32) {
        let value = value.clamp(macro_channels::FX_WET_MIN, macro_channels::FX_WET_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.flanger_wet = value;
        }

        self.apply_fx_flanger(deck);

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_channels::flanger_wet(deck), value);
    }

    /// Set the rate of the modulation LFO of the flanger of a deck.
    pub(super) fn set_fx_flanger_rate(&mut self, deck: u32, value: f32) {
        let value = value.clamp(MODULATION_RATE_MIN_HZ, MODULATION_RATE_MAX_HZ);

        if let Some(slot) = self.deck_mut(deck) {
            slot.flanger_rate_hz = value;
        }

        self.apply_fx_flanger(deck);
    }

    /// Set the depth of the modulation of the flanger of a deck.
    pub(super) fn set_fx_flanger_depth(&mut self, deck: u32, value: f32) {
        let value = value.clamp(0.0, MODULATION_DEPTH_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.flanger_depth = value;
        }

        self.apply_fx_flanger(deck);
    }

    /// Set the feedback of the delay line of the flanger of a deck.
    pub(super) fn set_fx_flanger_feedback(&mut self, deck: u32, value: f32) {
        let value = value.clamp(0.0, MODULATION_FEEDBACK_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.flanger_feedback = value;
        }

        self.apply_fx_flanger(deck);
    }

    /// Set the wet mix of the phaser of a deck.
    pub(super) fn set_fx_phaser_wet(&mut self, deck: u32, value: f32) {
        let value = value.clamp(macro_channels::FX_WET_MIN, macro_channels::FX_WET_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.phaser_wet = value;
        }

        self.apply_fx_phaser(deck);

        // The macro engine sees every move of the user: a recording
        // takes the change, a running macro loses the channel.
        self.note_macro_control(&macro_channels::phaser_wet(deck), value);
    }

    /// Set the rate of the modulation LFO of the phaser of a deck.
    pub(super) fn set_fx_phaser_rate(&mut self, deck: u32, value: f32) {
        let value = value.clamp(MODULATION_RATE_MIN_HZ, MODULATION_RATE_MAX_HZ);

        if let Some(slot) = self.deck_mut(deck) {
            slot.phaser_rate_hz = value;
        }

        self.apply_fx_phaser(deck);
    }

    /// Set the depth of the modulation of the phaser of a deck.
    pub(super) fn set_fx_phaser_depth(&mut self, deck: u32, value: f32) {
        let value = value.clamp(0.0, MODULATION_DEPTH_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.phaser_depth = value;
        }

        self.apply_fx_phaser(deck);
    }

    /// Set the feedback of the cascade of the phaser of a deck.
    pub(super) fn set_fx_phaser_feedback(&mut self, deck: u32, value: f32) {
        let value = value.clamp(0.0, MODULATION_FEEDBACK_MAX);

        if let Some(slot) = self.deck_mut(deck) {
            slot.phaser_feedback = value;
        }

        self.apply_fx_phaser(deck);
    }

    /// Send the flanger of a deck to the engine.
    pub(super) fn apply_fx_flanger(&mut self, deck: u32) {
        let (wet, rate_hz, depth, feedback) = match self.deck_at(deck as usize) {
            Some(slot) => (
                slot.fx_wet(slot.flanger_wet),
                slot.flanger_rate_hz,
                slot.flanger_depth,
                slot.flanger_feedback,
            ),
            None => return,
        };

        if let Some(engine) = self.engine.clone() {
            match engine.set_fx_flanger(deck, wet, rate_hz, depth, feedback) {
                Ok(()) => self.dispatched.push(EngineCommand::SetFxFlanger {
                    deck,
                    wet,
                    rate_hz,
                    depth,
                    feedback,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                }
            }
        }
    }

    /// Send the modulated effects of a deck to a new engine.
    ///
    /// A new engine knows nothing of the effects the deck was playing:
    /// the flanger and the phaser have to be sent again, or the deck
    /// loses them the next time the engine is opened.
    pub(super) fn reopen_fx_modulation(&mut self, deck: u32, engine: &Engine) {
        let (flanger_wet, flanger_rate, flanger_depth, flanger_feedback) =
            match self.deck_at(deck as usize) {
                Some(slot) => (
                    slot.fx_wet(slot.flanger_wet),
                    slot.flanger_rate_hz,
                    slot.flanger_depth,
                    slot.flanger_feedback,
                ),
                None => return,
            };

        if flanger_wet > 0.0 {
            match engine.set_fx_flanger(
                deck,
                flanger_wet,
                flanger_rate,
                flanger_depth,
                flanger_feedback,
            ) {
                Ok(()) => self.dispatched.push(EngineCommand::SetFxFlanger {
                    deck,
                    wet: flanger_wet,
                    rate_hz: flanger_rate,
                    depth: flanger_depth,
                    feedback: flanger_feedback,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        let (phaser_wet, phaser_rate, phaser_depth, phaser_feedback) =
            match self.deck_at(deck as usize) {
                Some(slot) => (
                    slot.fx_wet(slot.phaser_wet),
                    slot.phaser_rate_hz,
                    slot.phaser_depth,
                    slot.phaser_feedback,
                ),
                None => return,
            };

        if phaser_wet > 0.0 {
            match engine.set_fx_phaser(deck, phaser_wet, phaser_rate, phaser_depth, phaser_feedback)
            {
                Ok(()) => self.dispatched.push(EngineCommand::SetFxPhaser {
                    deck,
                    wet: phaser_wet,
                    rate_hz: phaser_rate,
                    depth: phaser_depth,
                    feedback: phaser_feedback,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }
    }

    /// Send the phaser of a deck to the engine.
    pub(super) fn apply_fx_phaser(&mut self, deck: u32) {
        let (wet, rate_hz, depth, feedback) = match self.deck_at(deck as usize) {
            Some(slot) => (
                slot.fx_wet(slot.phaser_wet),
                slot.phaser_rate_hz,
                slot.phaser_depth,
                slot.phaser_feedback,
            ),
            None => return,
        };

        if let Some(engine) = self.engine.clone() {
            match engine.set_fx_phaser(deck, wet, rate_hz, depth, feedback) {
                Ok(()) => self.dispatched.push(EngineCommand::SetFxPhaser {
                    deck,
                    wet,
                    rate_hz,
                    depth,
                    feedback,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                }
            }
        }
    }
}
