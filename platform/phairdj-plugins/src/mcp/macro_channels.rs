// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/macro_channels.rs — the channels the bridge of the agents accepts.
//!
//! Requirements: PLUG-007 (curated tool set), MACRO-003 (beat-relative
//! anchoring), MACRO-008 (fidelity of the replay).
//!
//! The definitions live in [`phairdj_core::macro_channels`]: the studio,
//! the bridge and the schema of the tool `create_macro` read them from
//! there, so that a name or a range exists only once in the repository
//! (PLUG-007, MACRO-008).
//!
//! This module is the door the bridge uses.  It carries no definition of
//! its own: the names of the controls, the control a name drives, the
//! scope of a channel and the range of its values are all defined in the
//! core crate.

pub use phairdj_core::macro_channels::{
    accepts, channels, echo_wet, eq_band, fader, filter, filter_resonance, find, is_curated, names,
    parse_control, range_of, scope_of, trim, value_ranges_description, MacroChannel,
    MacroChannelRange, MacroChannelScope, MacroControl, CROSSFADER, DECKS, EQ_BANDS,
};

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bridge_and_the_studio_read_the_same_set() {
        // The bridge of the agents refuses a step that names a channel
        // outside the curated set; the studio replays the steps it knows.
        // Both read the table of the core crate, so the two cannot drift
        // apart (PLUG-007, MACRO-008).
        for channel in channels() {
            assert!(is_curated(&channel.name));
            assert_eq!(parse_control(&channel.name), Some(channel.control));
            assert!(range_of(&channel.name).is_some());
            assert!(scope_of(&channel.name).is_some());
        }
    }

    #[test]
    fn the_channel_of_the_echo_is_the_one_the_transition_macro_uses() {
        // The built-in transition *Echo Out* of the core crate drives the
        // echo of a deck.  An agent that writes such a macro has to name
        // the very channel the transition uses, otherwise the macro would
        // sit in the store and do nothing (MACRO-008).
        for deck in 0..DECKS {
            assert_eq!(
                phairdj_macros::transition::echo_wet_channel(deck as u8),
                echo_wet(deck)
            );
            assert!(is_curated(&echo_wet(deck)));
        }
    }

    #[test]
    fn the_resonance_of_the_filter_of_a_deck_is_curated() {
        // The studio drives the resonance of the filter since the mixer of
        // the engine carries it; the bridge has to accept it as well, or
        // an agent cannot write such a macro (PLUG-007).
        for deck in 0..DECKS {
            let name = filter_resonance(deck);
            assert!(is_curated(&name));
            assert!(accepts(&name, 0.5));
            assert!(accepts(&name, 10.0));
            assert!(!accepts(&name, 0.4));
            assert!(!accepts(&name, 10.1));
        }
    }
}
