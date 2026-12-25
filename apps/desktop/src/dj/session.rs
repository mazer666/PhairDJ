// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/session.rs — what the session of the studio remembers.
//!
//! The studio remembers the tracks that played in the session: the DJ
//! sees at a glance which tracks of the library he already played, so
//! he does not play the same track twice by accident.
//!
//! The history belongs to the run of the program and not to the
//! library: the library is the data of the user and lives on the disk,
//! while the history of the session is a note of the evening.  Nothing
//! of it is written to the disk and nothing of it leaves the machine.

use std::collections::HashSet;

use phairdj_core::TrackId;

use super::DjState;

impl DjState {
    /// The tracks that played in this session.
    ///
    /// The list only knows the tracks of the library: a file that was
    /// dropped onto a deck without an identifier never enters it,
    /// because there is no track of the library to mark.
    pub fn played_tracks(&self) -> &HashSet<TrackId> {
        &self.played_tracks
    }

    /// True when the track played in this session.
    pub fn is_played(&self, track_id: TrackId) -> bool {
        self.played_tracks.contains(&track_id)
    }

    /// Note that the track on a deck played.
    ///
    /// The function is called when a deck starts playing and when the
    /// engine says that a deck plays.  A deck that does not play or
    /// that holds no track of the library adds nothing to the history:
    /// the studio remembers tracks, not decks.
    pub(super) fn note_played(&mut self, deck: u32) {
        let track_id = match self.deck_at(deck as usize) {
            Some(slot) if slot.playing => slot.track_id,
            _ => None,
        };

        if let Some(track_id) = track_id {
            self.played_tracks.insert(track_id);
        }
    }

    /// Forget the tracks that played in this session.
    ///
    /// The DJ calls it when he wants to play the same track again: the
    /// history of the evening starts over.
    pub(super) fn reset_played_tracks(&mut self) {
        self.played_tracks.clear();
    }
}
