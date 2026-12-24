// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/macro_channels.rs — the controls a transition macro may drive.
//!
//! Requirements: PLUG-007 (curated tool set), MACRO-003 (beat-relative
//! anchoring), MACRO-008 (fidelity of the replay).
//!
//! The names of the controls live here, so that the bridge and the studio
//! agree on them: the desktop shell builds the names of its channels from
//! this module, and the bridge refuses a step that names a control outside
//! the curated set.  One name lives in one place.
//!
//! The set is closed on purpose.  A macro that drives a control the studio
//! does not know would sit in the store and do nothing when it is
//! replayed — a promise the application cannot keep.

/// The name of the channel of the crossfader of the mixer.
pub const CROSSFADER: &str = "crossfader";

/// The number of decks the studio has.
pub const DECKS: u32 = 2;

/// The number of bands of the equaliser of a deck.
pub const EQ_BANDS: u32 = 3;

/// The name of the channel of the channel fader of a deck.
///
/// The deck is named by its place in the studio: 0 = deck A, 1 = deck B.
pub fn fader(deck: u32) -> String {
    format!("deck.{deck}.fader")
}

/// The name of the channel of the channel trim of a deck.
///
/// The trim is the gain in front of the fader; a macro that moves the
/// trim moves the level of the whole channel.
pub fn trim(deck: u32) -> String {
    format!("deck.{deck}.trim")
}

/// The name of the channel of the filter of a deck.
pub fn filter(deck: u32) -> String {
    format!("deck.{deck}.filter")
}

/// The name of the channel of a band of the equaliser of a deck.
///
/// The band is 0 = low, 1 = mid, 2 = high.
pub fn eq_band(deck: u32, band: u32) -> String {
    format!("deck.{deck}.eq.{}", band_name(band))
}

/// The name of the channel of the wet mix of the echo of a deck.
///
/// The echo is one of the two effects of the rack of a deck; the wet mix
/// is the share of the effect that is heard.  The name is the one the
/// built-in transition *Echo Out* uses, so that a macro an agent writes
/// drives the same control as the transition of the studio (MACRO-005,
/// MACRO-008).
pub fn echo_wet(deck: u32) -> String {
    format!("deck.{deck}.fx.echo.wet")
}

/// The name of a band of the equaliser.
fn band_name(band: u32) -> &'static str {
    match band {
        0 => "low",
        1 => "mid",
        _ => "high",
    }
}

/// Every channel name a macro may drive.
///
/// The list is the contract of the `create_macro` tool: the schema of the
/// tool carries the same names, so an agent never has to guess one.
pub fn all() -> Vec<String> {
    let mut names = vec![CROSSFADER.to_string()];
    for deck in 0..DECKS {
        names.push(fader(deck));
        names.push(trim(deck));
        names.push(filter(deck));
        names.push(echo_wet(deck));
        for band in 0..EQ_BANDS {
            names.push(eq_band(deck, band));
        }
    }
    names
}

/// True when the name is one of the curated channels.
pub fn is_curated(name: &str) -> bool {
    all().iter().any(|known| known == name)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crossfader_is_one_of_the_channels() {
        assert!(is_curated(CROSSFADER));
        assert_eq!(all().first().map(String::as_str), Some(CROSSFADER));
    }

    #[test]
    fn every_control_of_every_deck_is_a_channel() {
        for deck in 0..DECKS {
            assert!(is_curated(&fader(deck)));
            assert!(is_curated(&trim(deck)));
            assert!(is_curated(&filter(deck)));
            assert!(is_curated(&echo_wet(deck)));
            for band in 0..EQ_BANDS {
                assert!(is_curated(&eq_band(deck, band)));
            }
        }
    }

    #[test]
    fn the_channel_of_the_echo_is_the_one_the_transition_macro_uses() {
        // The built-in transition *Echo Out* of the core crate drives the
        // echo of a deck.  An agent that writes such a macro has to name
        // the very channel the transition uses, otherwise the macro
        // would sit in the store and do nothing (MACRO-008).
        for deck in 0..DECKS {
            assert_eq!(
                phairdj_macros::transition::echo_wet_channel(deck as u8),
                echo_wet(deck)
            );
            assert!(is_curated(&echo_wet(deck)));
        }
    }

    #[test]
    fn a_channel_outside_the_set_is_not_one() {
        assert!(!is_curated("deck.2.fader"));
        assert!(!is_curated("deck.0.eq.bass"));
        assert!(!is_curated("master.gain"));
        assert!(!is_curated(""));
    }

    #[test]
    fn the_names_of_the_channels_are_stable() {
        assert_eq!(fader(0), "deck.0.fader");
        assert_eq!(trim(1), "deck.1.trim");
        assert_eq!(filter(0), "deck.0.filter");
        assert_eq!(eq_band(0, 0), "deck.0.eq.low");
        assert_eq!(eq_band(0, 1), "deck.0.eq.mid");
        assert_eq!(eq_band(0, 2), "deck.0.eq.high");
    }
}
