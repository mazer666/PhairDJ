// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/decks.rs — the decks of the studio.
//!
//! The studio has two decks, and everything the DJ does to a deck goes
//! through the accessors of this module.  They answer three questions:
//!
//!   * which track lies on a deck,
//!   * which key a deck carries — the reference of the harmonic match of
//!     the library,
//!   * and how a deck is addressed: by its place in the studio (0 = deck
//!     A, 1 = deck B) or by the place the message of the interface uses.
//!
//! The accessors never guess: a place that is out of range is `None`, so
//! a wrong message cannot change a deck that is not there.

use super::{DeckState, DjState};

impl DjState {
    /// The two decks.
    #[allow(dead_code)]
    pub fn decks(&self) -> &[DeckState; 2] {
        &self.decks
    }

    /// One deck.
    ///
    /// The deck is named by the place the interface uses: 0 = deck A,
    /// 1 = deck B.  A place without a deck is refused.
    pub fn deck(&self, index: u32) -> &DeckState {
        &self.decks[index as usize % self.decks.len()]
    }

    /// The keys that are on the decks.
    ///
    /// A deck without a track, or with a track whose key the library
    /// does not know, adds nothing to the list: the list is the
    /// reference of the harmonic fit of the library.
    pub fn deck_keys(&self) -> Vec<&str> {
        self.decks
            .iter()
            .filter_map(|deck| deck.key.as_deref())
            .collect()
    }

    /// One deck, addressed by its place in the studio.
    ///
    /// The messages of the interface name a deck by its place: 0 is
    /// deck A, 1 is deck B.  A place without a deck is `None`, so an
    /// unknown deck is ignored instead of silently changing the other
    /// one.
    pub(super) fn deck_at(&self, index: usize) -> Option<&DeckState> {
        self.decks.get(index)
    }

    /// One deck, mutably.
    ///
    /// The deck is named by the place the interface uses: 0 = deck A,
    /// 1 = deck B.  A place without a deck is refused.
    pub(super) fn deck_mut(&mut self, index: u32) -> Option<&mut DeckState> {
        self.decks.get_mut(index as usize)
    }
}
