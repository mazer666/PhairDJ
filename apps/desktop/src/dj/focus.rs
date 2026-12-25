// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/focus.rs — the focused deck of the studio.
//!
//! The studio has two decks and one pair of hands: the deck that has
//! the focus is the deck the DJ works with.  The focus names the deck
//! the next action belongs to:
//!
//!   * the button of the library that loads onto the focused deck puts
//!     the track where the DJ expects it,
//!   * the pill in the header of a deck shows which deck has the
//!     focus,
//!   * the Tab key and the MIDI button move the focus to the other
//!     deck.
//!
//! The focus is a property of the session and not a setting of the
//! user: it starts on deck A and follows the DJ during the set.
//!
//! The focus never names a deck the studio does not have: a place that
//! is out of range is refused, so that a wrong message cannot move the
//! focus onto a deck that is not there.

use super::{DjState, DECK_COUNT};

/// The deck that has the focus when the studio starts.
pub const FOCUS_STARTS_ON_DECK_A: usize = 0;

impl DjState {
    /// The deck that has the focus.
    ///
    /// The answer is the place of the deck in the studio: 0 = deck A,
    /// 1 = deck B.
    pub fn focused_deck(&self) -> usize {
        self.focused_deck
    }

    /// The name of the focused deck in the interface.
    ///
    /// The name is the one the rest of the interface uses for a deck:
    /// "A" or "B".
    pub fn focused_deck_label(&self) -> &'static str {
        match self.focused_deck {
            0 => "A",
            1 => "B",
            _ => "?",
        }
    }

    /// The key of the track on the deck that has the focus.
    ///
    /// The answer is `None` when the focused deck carries no track, or
    /// a track whose key the library does not know: the key of the
    /// focused deck is the reference of the harmonic match of the
    /// library, and the studio never claims a key it does not know.
    pub fn focused_deck_key(&self) -> Option<&str> {
        self.decks
            .get(self.focused_deck)
            .and_then(|deck| deck.key.as_deref())
    }

    /// Put the focus on a deck.
    ///
    /// A deck the studio does not have is refused and the focus stays
    /// where it is.  The answer says whether the focus moved.
    pub fn set_focused_deck(&mut self, deck: usize) -> bool {
        if deck >= DECK_COUNT {
            return false;
        }

        self.focused_deck = deck;
        true
    }

    /// Move the focus to the other deck.
    ///
    /// The focus walks through the decks of the studio: with two decks
    /// the other one is always the one the focus is not on.
    pub fn toggle_focused_deck(&mut self) {
        self.focused_deck = (self.focused_deck + 1) % DECK_COUNT;
    }
}

/// Put the focus on a deck and say what happened.
///
/// A deck the studio does not have is refused: the focus stays where it
/// is and the notice of the studio says why.
pub fn set_focus(state: &mut DjState, deck: usize) {
    if !state.set_focused_deck(deck) {
        state.set_notice("There is no such deck.");
        return;
    }

    state.set_notice(format!(
        "Deck {} has the focus.",
        state.focused_deck_label()
    ));
}
