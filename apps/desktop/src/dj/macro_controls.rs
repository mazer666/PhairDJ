// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/macro_controls.rs — the controls the transition macros drive.
//!
//! The module holds the names of the channels and the way an event of a
//! macro reaches the studio:
//!
//!   * the channel names are the names of the store: `crossfader`,
//!     `deck.0.fader`, `deck.0.trim`, `deck.0.eq.low`, `deck.0.filter`
//!     and the same for the second deck.  The name of a channel is the
//!     one thing the recorder and the replay agree on,
//!   * the deck of the anchor is the deck the macro belongs to,
//!   * an event of a macro is applied through the very handlers the
//!     messages of the interface use, so that the engine and the
//!     interface never disagree about the mixer (MACRO-008).

use phairdj_core::types::Deck;
use phairdj_plugins::mcp::macro_channels;

use super::{DjState, DECK_A, DECK_B};

// ---------------------------------------------------------------------------
// The channels
// ---------------------------------------------------------------------------

/// The channel of the crossfader of the mixer.
///
/// The name lives in the plugin crate, where the bridge validates the
/// steps of a macro an agent writes; the studio and the bridge must not
/// disagree about the name of a control (PLUG-007, MACRO-008).
pub const CHANNEL_CROSSFADER: &str = macro_channels::CROSSFADER;

/// The name of the channel of the channel fader of a deck.
///
/// The deck is named by its place in the studio: 0 = deck A, 1 = deck
/// B.
pub fn fader_channel(deck: u32) -> String {
    macro_channels::fader(deck)
}

/// The name of the channel of the channel trim of a deck.
///
/// The trim is the gain in front of the fader; a macro that moves the
/// trim moves the level of the whole channel.
pub fn trim_channel(deck: u32) -> String {
    macro_channels::trim(deck)
}

/// The name of the channel of a band of the equaliser of a deck.
///
/// The band is 0 = low, 1 = mid, 2 = high.
pub fn eq_channel(deck: u32, band: u32) -> String {
    macro_channels::eq_band(deck, band)
}

/// The name of the channel of the filter of a deck.
pub fn filter_channel(deck: u32) -> String {
    macro_channels::filter(deck)
}

/// The name of the channel of the resonance of the filter of a deck.
///
/// The name follows the convention of the other channels of a deck:
/// `deck.0.filter_resonance`.  The studio records and replays the
/// channel itself; the curated set of the bridge lives in the plugin
/// crate and does not know the channel yet, so an agent cannot write a
/// macro that drives the resonance (PLUG-007).
pub fn filter_resonance_channel(deck: u32) -> String {
    format!("deck.{deck}.filter_resonance")
}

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

/// Apply one event of a macro to the studio.
///
/// The event goes through the handlers of the interface, so the engine
/// receives the change and the state of the studio stays the truth.
pub(super) fn apply_event(state: &mut DjState, channel: &str, value: f32) {
    if channel == CHANNEL_CROSSFADER {
        state.set_crossfader(value);
        return;
    }

    let Some(rest) = channel.strip_prefix("deck.") else {
        return;
    };

    let mut parts = rest.split('.');
    let Some(index) = parts.next().and_then(|value| value.parse::<u32>().ok()) else {
        return;
    };

    let Some(control) = parts.next() else {
        return;
    };

    match control {
        "fader" => state.set_fader(index, value),
        "trim" => state.set_trim(index, value),
        "filter" => state.set_filter(index, value),
        "filter_resonance" => state.set_filter_resonance(index, value),
        "fx" => {
            if let (Some("echo"), Some("wet")) = (parts.next(), parts.next()) {
                state.set_fx_echo_wet(index, value);
            }
        }
        "eq" => match parts.next() {
            Some("low") => state.set_eq(index, 0, value),
            Some("mid") => state.set_eq(index, 1, value),
            Some("high") => state.set_eq(index, 2, value),
            _ => {}
        },
        _ => {}
    }
}
