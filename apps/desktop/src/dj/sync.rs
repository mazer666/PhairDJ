// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/sync.rs — the continuous sync lock between the two decks (DECK-005).
//!
//! The sync of a deck is two steps: the tempo of the deck is set to the
//! tempo of the other deck and the two beatgrids are put on the same
//! beat.  The *lock* is what the studio adds on top of that: as long as
//! it is engaged, the locked deck follows every tempo change of the
//! other deck, so the two decks stay in the same tempo during a set.
//!
//! The lock lives in the interface, not in the engine: the engine knows
//! the playback speed of a deck and nothing else.  Every time the lock
//! holds a deck in step, the studio sends the new speed to the engine
//! with `set_tempo_ratio`, so what the interface shows and what the
//! engine plays stay the same.
//!
//! Three rules hold throughout:
//!
//!   * the lock of a deck is released when the user takes the tempo of
//!     that deck over: a tempo fader that is moved, a tempo that is
//!     reset and a track that is loaded all release it;
//!   * a deck can only follow the other deck when both decks know their
//!     tempo; without a tempo there is nothing to follow;
//!   * the lock never changes the tempo of the deck it is released from:
//!     the deck keeps the speed it had.

use super::beatgrid;
use super::*;

/// The number of the other deck of the studio.
///
/// A number that is not a deck of the studio has no other deck.
fn other_deck(index: u32) -> Option<u32> {
    match index {
        DECK_A => Some(DECK_B),
        DECK_B => Some(DECK_A),
        _ => None,
    }
}

impl DjState {
    /// Synchronise a deck with the other deck, or release the lock.
    ///
    /// The deck is named by its place in the studio: 0 = deck A, 1 is
    /// deck B.  A place without a deck is ignored, so an unknown deck
    /// changes nothing.
    ///
    /// The first press aligns the tempo and the phase of the deck with
    /// the other deck and latches the lock; a second press releases the
    /// lock and leaves the tempo of the deck where it is.
    ///
    /// A deck without a known tempo cannot be synced; the studio says
    /// so and leaves both decks alone.
    pub(super) fn sync_deck(&mut self, index: usize) {
        let Some(deck) = self.deck_at(index) else {
            return;
        };

        let deck_number = index as u32;

        let Some(other_index) = other_deck(deck_number) else {
            return;
        };

        let Some(other) = self.deck_at(other_index as usize) else {
            return;
        };

        // The second press releases the lock: the deck plays on its own
        // again and keeps the tempo it has.
        if deck.sync_locked {
            if let Some(slot) = self.deck_mut(deck_number) {
                slot.sync_locked = false;
            }

            self.notice = Some(format!(
                "Deck {} plays on its own again.",
                deck_label(deck_number)
            ));
            return;
        }

        let this_bpm = deck.bpm;
        let other_bpm = other.bpm;
        let other_tempo = other.tempo_ratio;

        if this_bpm <= 0.0 || other_bpm <= 0.0 {
            self.notice = Some(format!(
                "Deck {} cannot be synced: both decks need a known tempo.",
                deck_label(deck_number)
            ));
            return;
        }

        let ratio = ((other_bpm * other_tempo) / this_bpm).clamp(TEMPO_MIN, TEMPO_MAX);

        // The tempo is applied without touching the lock of this deck:
        // the sync is what puts the lock on.
        self.apply_tempo(deck_number, ratio);

        // The tempo alone leaves the two grids apart; the phase of the
        // grids is what the DJ hears as the beat.
        let aligned = beatgrid::sync_phase(self, index);

        if let Some(slot) = self.deck_mut(deck_number) {
            slot.sync_locked = true;
        }

        // The other deck may be locked to this one: it follows the new
        // tempo of this deck.
        self.refresh_sync_locks();

        self.notice = Some(if aligned {
            format!(
                "Deck {} is synced to deck {} ({:.2}x) and aligned to the beatgrid. The sync lock is engaged.",
                deck_label(deck_number),
                deck_label(other_index),
                ratio
            )
        } else {
            format!(
                "Deck {} is synced to deck {} ({:.2}x). The sync lock is engaged.",
                deck_label(deck_number),
                deck_label(other_index),
                ratio
            )
        });
    }

    /// Release the lock of a deck.
    ///
    /// The tempo of the deck is not touched: the deck keeps the speed
    /// it had, it only stops following the other deck.
    pub(super) fn release_sync_lock(&mut self, deck: u32) {
        if !self.deck(deck).sync_locked {
            return;
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.sync_locked = false;
        }
    }

    /// Hold the locked decks in the tempo of the deck that changed.
    ///
    /// The function restores the promise of the lock: a locked deck
    /// plays at the tempo of the other deck.  It is called after every
    /// change of a tempo or of a tempo of a track, because such a
    /// change moves a deck away from the other one.
    ///
    /// The function never changes the tempo of a deck that is not
    /// locked: a deck the user drives by hand stays where the user put
    /// it.
    pub(super) fn refresh_sync_locks(&mut self) {
        for index in [DECK_A, DECK_B] {
            if !self.deck(index).sync_locked {
                continue;
            }

            let Some(other) = other_deck(index) else {
                continue;
            };

            let locked_bpm = self.deck(index).bpm;
            let master_bpm = self.deck(other).bpm;

            if locked_bpm <= 0.0 || master_bpm <= 0.0 {
                // Without a tempo on both sides there is nothing to
                // follow; the deck keeps the tempo it has.
                continue;
            }

            let master_ratio = self.deck(other).tempo_ratio;
            let ratio = ((master_bpm * master_ratio) / locked_bpm).clamp(TEMPO_MIN, TEMPO_MAX);

            // The speed is applied without touching the lock: the lock
            // is what holds the deck in step.
            self.apply_tempo(index, ratio);
        }
    }
}
