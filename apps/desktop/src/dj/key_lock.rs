// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/key_lock.rs — the key lock (master tempo) of a deck.
//!
//! A deck has two ways to change its playback speed:
//!
//!   * *vinyl-style* (the default): the deck resamples the material, so
//!     the tempo and the pitch change together, the way a turntable
//!     behaves;
//!   * *key lock*: the deck rebuilds the material with a time-stretcher,
//!     so the tempo changes while the musical key stays where it was.
//!
//! The lock belongs to the track on the deck: a new track has another
//! key, so the lock is released when a track is loaded.  The engine is
//! told about every change, so the interface and the engine never
//! disagree about the key of a deck (DECK-006).

use super::*;

impl DjState {
    /// Engage or release the key lock of a deck (DECK-006).
    ///
    /// The deck is named by its place in the studio: 0 = deck A, 1 is
    /// deck B.  A place without a deck is ignored, so an unknown deck
    /// changes nothing.
    pub(super) fn toggle_key_lock(&mut self, index: usize) {
        let Some(deck) = self.deck_at(index) else {
            return;
        };

        let enabled = !deck.key_lock;
        let deck_number = index as u32;

        if let Some(engine) = self.engine.clone() {
            match engine.set_key_lock(deck_number, enabled) {
                Ok(()) => self.dispatched.push(EngineCommand::SetKeyLock {
                    deck: deck_number,
                    enabled,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck_number)));
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck_number) {
            slot.key_lock = enabled;
        }
    }

    /// Release the key lock of a deck.
    ///
    /// The function answers whether the deck plays vinyl-style again.  It
    /// answers "no" when the engine refused: the interface then keeps
    /// saying that the key lock is engaged, because the engine still
    /// preserves the key of the track.
    pub(super) fn release_key_lock(&mut self, deck: u32) -> bool {
        if !self.deck(deck).key_lock {
            return true;
        }

        let Some(engine) = self.engine.clone() else {
            // Without an engine only the state of the interface changes.
            return true;
        };

        match engine.set_key_lock(deck, false) {
            Ok(()) => {
                self.dispatched.push(EngineCommand::SetKeyLock {
                    deck,
                    enabled: false,
                });
                true
            }
            Err(error) => {
                self.errors
                    .push(format!("Deck {}: {error}", deck_label(deck)));
                false
            }
        }
    }
}
