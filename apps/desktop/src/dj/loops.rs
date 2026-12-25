// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/loops.rs — the auto loop of a deck and its sizes.
//!
//! The auto loop is a loop of one, two, four or eight beats that starts
//! at the playhead.  Choosing a size while the loop runs in that size
//! switches the loop off again, so the four buttons of the interface
//! are enough to place and to remove the loop.
//!
//! The length of the loop is counted in the sample rate of the engine:
//! the loop is the part of the file the engine plays back again.

use super::*;

impl DjState {
    /// Switch the loop of a deck on or off.
    ///
    /// The loop keeps the size it was given last; the button of the
    /// transport is the way to the size of four beats.
    pub(super) fn toggle_loop(&mut self, deck: u32) {
        if self.deck(deck).loop_enabled {
            self.remove_loop(deck);
            return;
        }

        let beats = self.deck(deck).loop_beats;
        self.apply_loop(deck, beats);
    }

    /// Choose the size of the auto loop of a deck.
    ///
    /// The loop is placed at the playhead in the new size.  Choosing the
    /// size the loop already runs in switches the loop off.
    pub(super) fn set_loop_beats(&mut self, deck: u32, beats: u32) {
        if !LOOP_BEAT_SIZES.contains(&beats) {
            self.errors.push(format!(
                "Deck {}: a loop of {beats} beats is not one of the sizes of the studio.",
                deck_label(deck)
            ));
            return;
        }

        if self.deck(deck).loop_is_active_at(beats) {
            self.remove_loop(deck);
            return;
        }

        self.apply_loop(deck, beats);
    }

    /// The region of the auto loop of a deck.
    ///
    /// The loop starts at the playhead and is as long as the loop beats
    /// of the deck.  Without a known tempo the loop is one second long,
    /// so the button always does something.
    pub(super) fn loop_region(&self, deck: u32) -> (u64, u64) {
        let beats = self.deck(deck).loop_beats;
        self.loop_region_in_beats(deck, beats)
    }

    /// The length of the auto loop of a deck in seconds.
    ///
    /// The length is shown next to the buttons of the loop, so the DJ
    /// can see how long the loop is before the loop is placed.
    pub fn loop_seconds(&self, deck: u32) -> f32 {
        let (start, end) = self.loop_region(deck);

        if self.sample_rate == 0 {
            return 0.0;
        }

        (end - start) as f32 / self.sample_rate as f32
    }

    /// The region of a loop of a given size.
    ///
    /// The region starts at the playhead and is as long as the given
    /// number of beats.  Without a known tempo the loop is one second
    /// long, so the button always does something.
    fn loop_region_in_beats(&self, deck: u32, beats: u32) -> (u64, u64) {
        let slot = self.deck(deck);
        let start = slot.position_frames;

        let seconds = if slot.bpm > 0.0 {
            beats as f32 * 60.0 / slot.bpm
        } else {
            1.0
        };

        let length = (seconds * self.sample_rate as f32) as u64;
        let end = start.saturating_add(length).min(slot.total_frames);

        (start, end.max(start))
    }

    /// The region the auto loop of a deck gets.
    ///
    /// The region starts at the playhead and is as long as the loop
    /// beats of the deck.  The quantize mode of the deck moves the start
    /// of the loop to the nearest beat of the beatgrid; the length of
    /// the loop stays the same (DECK-004).
    pub(super) fn placed_loop_region(&self, deck: u32, beats: u32) -> (u64, u64) {
        let region = self.loop_region_in_beats(deck, beats);

        super::quantize::quantize_region(self.deck(deck), self.sample_rate(), region)
    }

    /// Place the loop of a deck and switch it on.
    fn apply_loop(&mut self, deck: u32, beats: u32) {
        let (start, end) = self.placed_loop_region(deck, beats);

        if let Some(engine) = self.engine.clone() {
            match engine.set_loop(deck, start, end, true) {
                Ok(()) => self.dispatched.push(EngineCommand::SetLoop {
                    deck,
                    start,
                    end,
                    enabled: true,
                }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.loop_beats = beats;
            deck_state.loop_enabled = true;
            // The region is remembered: the deck runs inside of it, and
            // the interface shows the region that runs (DECK-001).
            deck_state.loop_region = Some((start, end));
        }
    }

    /// Remove the loop of a deck.
    fn remove_loop(&mut self, deck: u32) {
        if let Some(engine) = self.engine.clone() {
            match engine.clear_loop(deck) {
                Ok(()) => self.dispatched.push(EngineCommand::ClearLoop { deck }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return;
                }
            }
        }

        if let Some(deck_state) = self.deck_mut(deck) {
            deck_state.loop_enabled = false;
            deck_state.loop_region = None;
        }
    }

    /// The region of the loop that runs on a deck, when one runs.
    ///
    /// The region is the pair of the frame the loop starts at and the
    /// frame it ends at.  A deck without a running loop holds no region,
    /// and the interface shows nothing.
    pub fn active_loop_region(&self, deck: u32) -> Option<(u64, u64)> {
        self.deck(deck).loop_region
    }

    /// Read the loop of every deck back from the engine.
    ///
    /// The engine is the one that knows whether a loop runs: the end of
    /// a beat-roll and the release of the slip mode clear the loop in
    /// the engine, and the interface has to follow it (DECK-001).
    ///
    /// A deck whose loop the engine holds runs that loop; the region of
    /// the deck is the region of the engine.  A deck whose loop the
    /// engine does not hold runs no loop: the region is gone, the flag
    /// of the loop is down, and the beat-roll is over as well — a
    /// beat-roll runs on a loop of the engine.
    pub(super) fn refresh_loop_regions(&mut self, engine: &Engine) {
        for index in 0..self.decks.len() {
            let deck = index as u32;
            let region = engine.loop_region(deck);

            let Some(slot) = self.deck_mut(deck) else {
                continue;
            };

            match region {
                Some((start, end)) => {
                    slot.loop_enabled = true;
                    slot.loop_region = Some((start, end));
                }
                None => {
                    slot.loop_enabled = false;
                    slot.loop_region = None;
                    slot.beat_roll_beats = None;
                }
            }
        }
    }
}
