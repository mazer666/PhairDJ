// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/macro_controls.rs — the controls the transition macros drive.
//!
//! The names of the channels and the ranges of their values live in
//! `phairdj-core::macro_channels`: the studio, the bridge of the agents
//! and the schema of the tool `create_macro` read them from there, so that
//! they cannot disagree about a name or about a range (PLUG-007,
//! MACRO-008).
//!
//! The module holds the way an event of a macro reaches the studio:
//!
//!   * the name of a channel is the one thing the recorder and the replay
//!     agree on,
//!   * the deck of the anchor is the deck the macro belongs to,
//!   * an event of a macro is applied through the very handlers the
//!     messages of the interface use, so that the engine and the
//!     interface never disagree about the mixer (MACRO-008).

use phairdj_core::macro_channels::{self, MacroControl};
use phairdj_core::types::Deck;

use super::{DjState, DECK_A, DECK_B};

// ---------------------------------------------------------------------------
// The deck the macro is anchored to
// ---------------------------------------------------------------------------

/// The deck the macro is anchored to.
///
/// The anchor is the deck that plays and knows its tempo; a studio
/// without a playing deck is anchored to the first deck that knows its
/// tempo.  A studio without a known tempo has no anchor: the macro
/// cannot be recorded or replayed then, because the musical position
/// of the events would be unknown.
pub(super) fn anchor_deck(state: &DjState) -> Option<(u32, f32)> {
    for index in [DECK_A, DECK_B] {
        let deck = state.deck(index);
        if deck.playing && deck.bpm > 0.0 {
            return Some((index, deck.bpm * deck.tempo_ratio));
        }
    }

    for index in [DECK_A, DECK_B] {
        let deck = state.deck(index);
        if deck.bpm > 0.0 {
            return Some((index, deck.bpm * deck.tempo_ratio));
        }
    }

    None
}

/// The deck of the core crate that belongs to a place of the studio.
pub(super) fn deck_of(index: u32) -> Deck {
    match index {
        DECK_A => Deck::A,
        DECK_B => Deck::B,
        _ => Deck::A,
    }
}

// ---------------------------------------------------------------------------
// The application of an event
// ---------------------------------------------------------------------------

/// Apply one event of a macro to the studio.
///
/// The event goes through the handlers of the interface, so the engine
/// receives the change and the state of the studio stays the truth.
///
/// The name of the channel is read with the vocabulary of the core crate:
/// a name that names no control of the studio drives nothing, and a name
/// that names a deck the studio does not have is refused as well.
pub(super) fn apply_event(state: &mut DjState, channel: &str, value: f32) {
    match macro_channels::parse_control(channel) {
        Some(MacroControl::Crossfader) => state.set_crossfader(value),
        Some(MacroControl::Fader { deck }) => state.set_fader(deck, value),
        Some(MacroControl::Trim { deck }) => state.set_trim(deck, value),
        Some(MacroControl::Filter { deck }) => state.set_filter(deck, value),
        Some(MacroControl::FilterResonance { deck }) => {
            state.set_filter_resonance(deck, value);
        }
        Some(MacroControl::EqBand { deck, band }) => state.set_eq(deck, band, value),
        Some(MacroControl::EchoWet { deck }) => state.set_fx_echo_wet(deck, value),
        Some(MacroControl::FxFlangerWet { deck }) => state.set_fx_flanger_wet(deck, value),
        Some(MacroControl::FxPhaserWet { deck }) => state.set_fx_phaser_wet(deck, value),
        None => {}
    }
}
