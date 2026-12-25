// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/clone_deck.rs — the instant double: the clone of a deck.
//!
//! The clone puts the track of a deck onto the other deck: the same
//! file, the same tempo, the same key lock and the same place in the
//! track.  The DJ uses it for the instant double of a track he likes,
//! for the check of a mix and for the phrase he wants to hear twice.
//!
//! Two rules hold:
//!
//!   * a deck without a track cannot be cloned: the studio says so and
//!     changes nothing;
//!   * the other deck must be stopped: a deck that plays is replaced
//!     only after the user confirms it a second time, so a click in the
//!     wrong place never cuts the sound of the room.
//!
//! The clone does not start the other deck: the DJ decides when the
//! second deck comes in.

use super::*;

/// The label of the deck that is cloned into the other one.
///
/// The function names the deck of the room, so that the notice of the
/// studio reads the way the interface labels the decks.
fn deck_name(deck: u32) -> &'static str {
    match deck {
        DECK_A => "A",
        DECK_B => "B",
        _ => "?",
    }
}

impl DjState {
    /// Put the track of a deck onto the other deck.
    ///
    /// The deck is named by its place in the studio: 0 = deck A, 1 =
    /// deck B.  A place without a deck is refused, so a wrong deck
    /// changes nothing.
    pub(super) fn clone_deck_to_other(&mut self, source: usize) -> Task<DjMessage> {
        let Some(source_deck) = self.deck_at(source) else {
            return Task::none();
        };

        let Some(path) = source_deck.path.clone() else {
            self.notice = Some(format!(
                "Deck {} holds no track to clone.",
                deck_name(source as u32)
            ));
            return Task::none();
        };

        // The track of the source deck, read before the other deck is
        // touched: the clone carries the file and the values of the
        // library that belong to it.
        let track = LoadedTrack {
            path,
            title: source_deck.title.clone(),
            artist: source_deck.artist.clone(),
            bpm: if source_deck.bpm > 0.0 {
                Some(source_deck.bpm)
            } else {
                None
            },
            key: source_deck.key.clone(),
            track_id: source_deck.track_id,
            content_hash: source_deck.content_hash.clone(),
            loudness: source_deck.loudness,
        };

        let tempo_ratio = source_deck.tempo_ratio;
        let key_lock = source_deck.key_lock;
        let position_frames = source_deck.position_frames;
        let total_frames = source_deck.total_frames;

        let target = 1 - source;
        let target_deck = target as u32;

        // The other deck must be stopped: a deck that plays is only
        // replaced after the user confirmed it a second time.
        if self.deck(target_deck).playing && self.pending_clone != Some(source) {
            self.pending_clone = Some(source);
            self.notice = Some(format!(
                "Deck {} plays. Press CLONE again to replace its track.",
                deck_name(target_deck)
            ));
            return Task::none();
        }

        self.pending_clone = None;

        let task = self.load_track(target_deck, track);

        // The clone is the same file, so the other deck knows the length
        // of the track as well: the position of the source deck fits
        // into it.
        if total_frames > 0 {
            if let Some(slot) = self.deck_mut(target_deck) {
                slot.total_frames = total_frames;
            }
        }

        // The tempo, the key lock and the place in the track are those of
        // the source deck: the clone plays the same way.
        self.apply_tempo(target_deck, tempo_ratio);
        self.apply_key_lock(target_deck, key_lock);
        self.seek(target_deck, position_frames);

        self.notice = Some(format!(
            "Deck {} now holds the track of deck {}.",
            deck_name(target_deck),
            deck_name(source as u32)
        ));

        task
    }

    /// True when the clone of a deck waits for the confirmation of the
    /// user.
    ///
    /// The confirmation is asked for when the other deck plays: the
    /// studio replaces a playing deck only after the second click.
    pub fn clone_awaits_confirmation(&self, source: usize) -> bool {
        self.pending_clone == Some(source)
    }
}
