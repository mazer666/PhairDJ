// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/platter_control.rs — the jog bend and the vinyl brake of a deck.
//!
//! The jog bend is the hand on the platter: it multiplies the effective
//! speed of the deck without touching the tempo ratio of the user, so
//! that the tempo slider keeps its value while the platter is turned.
//! The vinyl brake is the ramp that brings the deck to a stop and pauses
//! it cleanly.
//!
//! The bend belongs to the hand: when the messages of the interface
//! stop, the deck goes back to the normal speed.  The watchdog of the
//! studio makes sure that a drag that ends outside the platter cannot
//! leave a deck bent forever.
//!
//! The thresholds of the two controls live here, in one place, so that
//! no module holds a second copy of them.  The values themselves are
//! settings of the product: they come from `config/defaults.toml` and
//! are read through `phairdj_core::config`.

use super::commands::EngineCommand;
use super::{DjState, DECK_COUNT};
use phairdj_core::config::PlatterSettings;

/// The number of ticks the bend of a deck is held after the last message.
///
/// The tick of the studio runs every 33 ms, so eight ticks are a little
/// over a quarter of a second.  A drag sends a message every time the
/// mouse moves, so the bend is held for as long as the hand is on the
/// platter.
pub const JOG_HOLD_TICKS: u8 = 8;

/// The bend of a deck that means the normal speed.
const NEUTRAL_BEND: f32 = 1.0;

/// The difference below which two bends are the same bend.
const BEND_EPSILON: f32 = 1.0e-4;

impl DjState {
    /// The settings of the platter and the vinyl brake.
    ///
    /// They come from the settings of the user; the studio keeps them
    /// so that the platter always works with the limits the DJ chose.
    pub fn platter(&self) -> &PlatterSettings {
        &self.platter
    }

    /// Take the settings of the platter over.
    ///
    /// The studio calls the function when the settings of the user are
    /// loaded or saved; the next brake and the next bend use them.
    pub fn set_platter_settings(&mut self, platter: PlatterSettings) {
        self.platter = platter;
    }

    /// The length of the ramp of the vinyl brake, in milliseconds.
    pub fn vinyl_brake_duration_ms(&self) -> u32 {
        self.platter.vinyl_brake_duration_ms()
    }

    /// The range the jog bend may bend a deck to.
    pub fn jog_bend_range(&self) -> (f32, f32) {
        self.platter.jog_bend_range()
    }
}

/// Set the jog bend of a deck.
///
/// The bend is clamped to the range the DJ chose in the settings: the
/// studio never sends a value the engine would refuse.
pub fn apply_jog_bend(state: &mut DjState, deck: u32, bend_ratio: f32) {
    let (minimum, maximum) = state.jog_bend_range();
    let bend_ratio = bend_ratio.clamp(minimum, maximum);

    if let Some(engine) = state.engine.clone() {
        match engine.set_jog_bend(deck, bend_ratio) {
            Ok(()) => state
                .dispatched
                .push(EngineCommand::SetJogBend { deck, bend_ratio }),
            Err(error) => {
                state
                    .errors
                    .push(format!("Deck {}: {error}", super::deck_label(deck)));
                return;
            }
        }
    }

    if let Some(slot) = state.deck_mut(deck) {
        slot.jog_bend = bend_ratio;
        // A bend at the normal speed is not held: the deck plays at the
        // speed of its tempo slider.
        slot.jog_hold_ticks = if is_neutral(bend_ratio) {
            0
        } else {
            JOG_HOLD_TICKS
        };
    }
}

/// Start the vinyl brake of a deck.
///
/// The engine slows the deck down to a stop over the length of the ramp
/// and pauses it when the ramp ends.  A deck that does not play has
/// nothing to brake: the engine refuses the request and the studio says
/// why.
pub fn apply_vinyl_brake(state: &mut DjState, deck: u32) {
    let duration_ms = state.vinyl_brake_duration_ms();

    if let Some(engine) = state.engine.clone() {
        match engine.vinyl_brake(deck, duration_ms) {
            Ok(()) => state
                .dispatched
                .push(EngineCommand::VinylBrake { deck, duration_ms }),
            Err(error) => {
                state
                    .errors
                    .push(format!("Deck {}: {error}", super::deck_label(deck)));
                return;
            }
        }
    }

    // The state of the interface is the truth about what the interface
    // asked the engine to do: the brake runs until the engine says that
    // it is over.
    if let Some(slot) = state.deck_mut(deck) {
        slot.vinyl_braking = true;
    }
}

/// Hold the bend of a deck while the hand is on the platter.
///
/// The tick of the studio calls the function every 33 ms.  A bend that
/// was bent a moment ago is held; a bend that was not touched any more
/// goes back to the normal speed.  The release of the mouse sends the
/// message itself, so the deck is free again at once; the watchdog only
/// catches the drag that ended outside the platter.
pub fn tick_jog_hold(state: &mut DjState) {
    let mut restore = Vec::new();

    for deck in 0..DECK_COUNT as u32 {
        let Some(slot) = state.deck_mut(deck) else {
            continue;
        };

        if slot.jog_hold_ticks > 0 {
            slot.jog_hold_ticks -= 1;
            continue;
        }

        if !is_neutral(slot.jog_bend) {
            restore.push(deck);
        }
    }

    for deck in restore {
        apply_jog_bend(state, deck, NEUTRAL_BEND);
    }
}

/// True when a bend is the normal speed.
fn is_neutral(bend_ratio: f32) -> bool {
    (bend_ratio - NEUTRAL_BEND).abs() <= BEND_EPSILON
}
