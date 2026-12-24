// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/hot_cues.rs — the cue points of a deck.
//!
//! A hot cue pad behaves the way a DJ expects it to: the first press
//! stores the playhead as a cue point, every press after that jumps
//! back to it.  The cue point of a pad can be removed again, so a pad
//! that was pressed by accident does not stay in the way.
//!
//! The cue button of the transport is the other cue point of a deck.  It
//! keeps its frame in the state of the deck and jumps with a seek of the
//! engine, so that the eight cue points of the engine belong to the
//! eight hot cue pads and the two never fight over the same slot.

use super::*;

impl DjState {
    /// Store the playhead of a deck as its cue point.
    ///
    /// The frame stays in the state of the deck; the jump uses it as a
    /// seek, so the cue point of the transport needs no slot of the
    /// engine.
    pub(super) fn set_cue(&mut self, deck: u32) {
        let frame = self.deck(deck).position_frames;

        if let Some(slot) = self.deck_mut(deck) {
            slot.cue_frame = Some(frame);
        }
    }

    /// Jump a deck to its cue point.
    pub(super) fn jump_to_cue(&mut self, deck: u32) {
        let Some(frame) = self.deck(deck).cue_frame else {
            self.errors
                .push(format!("Deck {} has no cue point.", deck_label(deck)));
            return;
        };

        if let Some(engine) = self.engine.clone() {
            match engine.seek(deck, frame) {
                Ok(()) => self.dispatched.push(EngineCommand::Seek { deck, frame }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }

            let position = engine.position(deck);
            if let Some(slot) = self.deck_mut(deck) {
                slot.position_frames = position;
            }
        }
    }

    /// Press a hot cue pad of a deck.
    ///
    /// An empty pad stores the playhead as its cue point; a pad that
    /// holds a cue point jumps to it.
    pub(super) fn press_hot_cue_pad(&mut self, deck: u32, slot: u32) {
        let Some(slot) = hot_cue_slot(slot) else {
            return;
        };

        if self.deck(deck).hot_cue(slot).is_some() {
            self.jump_to_hot_cue(deck, slot);
        } else {
            self.set_hot_cue(deck, slot);
        }
    }

    /// Remove the cue point of a hot cue pad.
    pub(super) fn clear_hot_cue(&mut self, deck: u32, slot: u32) {
        let Some(slot) = hot_cue_slot(slot) else {
            return;
        };

        if self.deck(deck).hot_cue(slot).is_none() {
            self.errors.push(format!(
                "Deck {} has no hot cue in pad {}.",
                deck_label(deck),
                slot + 1
            ));
            return;
        }

        if let Some(engine) = self.engine.clone() {
            match engine.clear_cue(deck, slot as u32) {
                Ok(()) => self.dispatched.push(EngineCommand::ClearCue {
                    deck,
                    slot: slot as u32,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.hot_cues[slot] = None;
        }

        // The cue point of the pad leaves the library with the pad: the
        // track does not keep a cue point the user threw away (DECK-003).
        super::hot_cue_store::clear_stored_hot_cue(self, deck, slot);
    }

    /// Store the playhead of a deck as the cue point of a hot cue pad.
    fn set_hot_cue(&mut self, deck: u32, slot: usize) {
        let frame = self.deck(deck).position_frames;

        if let Some(engine) = self.engine.clone() {
            match engine.set_cue(deck, slot as u32, frame) {
                Ok(()) => self.dispatched.push(EngineCommand::SetCue {
                    deck,
                    slot: slot as u32,
                    frame,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.hot_cues[slot] = Some(frame);
        }

        // The cue point of the pad is stored with the track: the pads
        // show it again when the track is loaded (DECK-003).
        super::hot_cue_store::persist_hot_cue(self, deck, slot, frame);
    }

    /// Jump a deck to the cue point of a hot cue pad.
    fn jump_to_hot_cue(&mut self, deck: u32, slot: usize) {
        if let Some(engine) = self.engine.clone() {
            match engine.jump_to_cue(deck, slot as u32) {
                Ok(()) => self.dispatched.push(EngineCommand::JumpToCue {
                    deck,
                    slot: slot as u32,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }

            // The engine reports where the deck is now; the playhead of
            // the interface follows it.
            let position = engine.position(deck);
            if let Some(deck_state) = self.deck_mut(deck) {
                deck_state.position_frames = position;
            }
        }
    }
}

/// The slot of a hot cue pad, when the pad exists.
///
/// A pad outside of the eight pads of a deck is not a pad; such a
/// message is ignored instead of changing another pad.
fn hot_cue_slot(slot: u32) -> Option<usize> {
    if (slot as usize) < HOT_CUE_SLOTS {
        Some(slot as usize)
    } else {
        None
    }
}
