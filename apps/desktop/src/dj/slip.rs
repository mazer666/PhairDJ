// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/slip.rs — the slip mode and the beat-roll of a deck.
//!
//! The slip mode keeps a hidden playhead next to the audible one.  While
//! it is engaged the hidden playhead advances with the material and
//! ignores every jump of the real playhead — a loop wrap, a hot cue, a
//! seek.  Releasing the slip mode, or leaving a loop while it is engaged,
//! snaps the real playhead to the hidden one.
//!
//! The beat-roll is a loop of a fraction of a beat that runs while the
//! slip mode is engaged: the deck plays the loop, the track keeps running
//! underneath, and the deck continues where the track was when the
//! beat-roll ends.
//!
//! The native engine already carries the slip mode; this module is the
//! wiring of the studio: the messages, the state of the deck, the loop of
//! the beat-roll and the hidden playhead the interface shows.

use super::commands::EngineCommand;
use super::types::DeckState;
use super::{deck_label, DjState};

/// The sizes of the beat-roll pads, in beats.
///
/// A beat-roll is shorter than a loop: a quarter beat, a half beat, a
/// beat and two beats.
pub const BEAT_ROLL_BEATS: [f32; 4] = [0.25, 0.5, 1.0, 2.0];

impl DeckState {
    /// True when the deck runs a beat-roll of the given size.
    pub fn beat_roll_is_active_at(&self, beats: f32) -> bool {
        self.beat_roll_beats == Some(beats)
    }
}

impl DjState {
    /// The tempo the studio assumes when a deck has no known tempo.
    ///
    /// A deck without a tempo — a track the analysis does not know —
    /// still has to answer the pad of the DJ, so the beat-roll falls
    /// back to the tempo of the settings and says so in the notice of
    /// the studio.
    pub fn fallback_bpm(&self) -> f32 {
        self.fallback_bpm
    }

    /// Set the tempo the studio assumes when a deck has no known tempo.
    ///
    /// The value comes from the settings of the user; it is brought
    /// into the accepted range, so that the studio never calculates
    /// with an impossible tempo.
    pub fn set_fallback_bpm(&mut self, bpm: f32) {
        self.fallback_bpm = phairdj_core::config::clamp_fallback_bpm(bpm);
    }

    /// Switch the slip mode of a deck on or off.
    ///
    /// While the slip mode is engaged the deck keeps a hidden playhead
    /// that advances with the material.  Releasing the mode snaps the
    /// deck to the hidden playhead, so the track continues where it
    /// would have been.
    pub(super) fn toggle_slip(&mut self, deck: u32) {
        // A beat-roll runs on the slip mode: the mode belongs to the
        // roll and comes back when the roll ends.  Releasing it here
        // would leave the deck in a loop without a hidden playhead.
        if self.deck(deck).beat_roll_beats.is_some() {
            self.notice = Some(format!(
                "The beat-roll of deck {} runs; the slip mode comes back when it ends.",
                deck_label(deck)
            ));
            return;
        }

        let next = !self.deck(deck).slip_enabled;

        if !self.apply_slip(deck, next) {
            return;
        }

        self.notice = Some(if next {
            format!(
                "The slip mode of deck {} is on: the deck comes back to the track.",
                deck_label(deck)
            )
        } else {
            format!("The slip mode of deck {} is off.", deck_label(deck))
        });
    }

    /// Switch a beat-roll of a deck on or off.
    ///
    /// The pad that runs switches the beat-roll off again; a pad of
    /// another size moves the beat-roll to that size.
    pub(super) fn toggle_beat_roll(&mut self, deck: u32, beats: f32) {
        if !BEAT_ROLL_BEATS.contains(&beats) {
            self.errors.push(format!(
                "Deck {}: a beat-roll of {beats} beats is not one of the pads of the studio.",
                deck_label(deck)
            ));
            return;
        }

        if self.deck(deck).beat_roll_is_active_at(beats) {
            self.end_beat_roll(deck);
            return;
        }

        self.start_beat_roll(deck, beats);
    }

    /// Engage or release the slip mode of a deck on the engine.
    ///
    /// Returns false when the engine refused the change; the state of
    /// the deck then stays as it was.
    fn apply_slip(&mut self, deck: u32, enabled: bool) -> bool {
        if let Some(engine) = self.engine.clone() {
            match engine.set_slip(deck, enabled) {
                Ok(()) => self
                    .dispatched
                    .push(EngineCommand::SetSlip { deck, enabled }),
                Err(error) => {
                    self.errors
                        .push(format!("Deck {}: {error}", deck_label(deck)));
                    return false;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.slip_enabled = enabled;
            if enabled {
                // The hidden playhead starts where the real one stands.
                slot.slip_frame = slot.position_frames;
            }
        }

        true
    }

    /// Start a beat-roll of a deck.
    ///
    /// The slip mode comes first: the hidden playhead has to stand where
    /// the deck stands before the loop of the roll begins.
    fn start_beat_roll(&mut self, deck: u32, beats: f32) {
        let was_slip = self.deck(deck).slip_enabled;

        if !was_slip && !self.apply_slip(deck, true) {
            return;
        }

        let (start, end) = self.placed_beat_roll_region(deck, beats);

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
                    // The beat-roll did not start: the slip mode of
                    // before has to come back.
                    if !was_slip {
                        self.apply_slip(deck, false);
                    }
                    return;
                }
            }
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.slip_before_roll = was_slip;
            slot.beat_roll_beats = Some(beats);
            slot.loop_enabled = true;
            slot.slip_enabled = true;
            // The region of the roll is remembered: the deck runs inside
            // of it, and the interface shows the region that runs.
            slot.loop_region = Some((start, end));
        }

        if self.deck(deck).bpm <= 0.0 {
            let fallback = self.fallback_bpm();
            self.notice = Some(format!(
                "Deck {} has no known tempo; the beat-roll of {beats} beat(s) uses {fallback} BPM.",
                deck_label(deck)
            ));
        }
    }

    /// End the beat-roll of a deck.
    ///
    /// The loop of the roll goes away and the engine snaps the deck to
    /// the hidden playhead.  The slip mode of before the roll comes back:
    /// a deck that ran in the slip mode keeps running in it.
    fn end_beat_roll(&mut self, deck: u32) {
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

        let restore = self.deck(deck).slip_before_roll;

        if !restore && !self.apply_slip(deck, false) {
            return;
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.beat_roll_beats = None;
            slot.slip_before_roll = false;
            slot.loop_enabled = false;
            slot.loop_region = None;
            slot.slip_enabled = restore;
            // The engine snapped the deck to the hidden playhead: the
            // track continues where it was.
            slot.position_frames = slot.slip_frame;
        }

        self.notice = Some(format!(
            "The beat-roll of deck {} is over; the deck continues with the track.",
            deck_label(deck)
        ));
    }

    /// Release the slip mode of a deck and everything that runs on it.
    ///
    /// A new track has no hidden playhead: the slip mode, the beat-roll
    /// and the loop of the roll are gone with the old track.
    pub(super) fn release_slip(&mut self, deck: u32) {
        let had_roll = self.deck(deck).beat_roll_beats.is_some();

        if had_roll {
            if let Some(engine) = self.engine.clone() {
                match engine.clear_loop(deck) {
                    Ok(()) => self.dispatched.push(EngineCommand::ClearLoop { deck }),
                    Err(error) => {
                        self.errors
                            .push(format!("Deck {}: {error}", deck_label(deck)));
                    }
                }
            }
        }

        if self.deck(deck).slip_enabled {
            self.apply_slip(deck, false);
        }

        if let Some(slot) = self.deck_mut(deck) {
            slot.slip_enabled = false;
            slot.slip_frame = 0;
            slot.beat_roll_beats = None;
            slot.slip_before_roll = false;
        }
    }

    /// The region of a beat-roll of a deck.
    ///
    /// The region starts at the playhead and is as long as the given
    /// number of beats.  A deck without a known tempo uses the fallback
    /// tempo, so the pad always does something.
    pub(super) fn beat_roll_region(&self, deck: u32, beats: f32) -> (u64, u64) {
        let slot = self.deck(deck);
        let start = slot.position_frames;

        let bpm = if slot.bpm > 0.0 {
            slot.bpm
        } else {
            self.fallback_bpm
        };

        let seconds = beats * 60.0 / bpm;
        let length = (seconds * self.sample_rate as f32) as u64;
        let end = start.saturating_add(length).min(slot.total_frames);

        (start, end.max(start))
    }

    /// The region a beat-roll of a deck gets.
    ///
    /// The region starts at the playhead and is as long as the given
    /// number of beats.  The quantize mode of the deck moves the start
    /// of the roll to the nearest beat of the beatgrid; the length of
    /// the roll stays the same (DECK-004).
    pub(super) fn placed_beat_roll_region(&self, deck: u32, beats: f32) -> (u64, u64) {
        let region = self.beat_roll_region(deck, beats);

        super::quantize::quantize_region(self.deck(deck), self.sample_rate(), region)
    }

    /// The length of a beat-roll of a deck in seconds.
    ///
    /// The length is shown next to the pads, so the DJ can see how long
    /// a beat-roll is before the pad is pressed.
    pub fn beat_roll_seconds(&self, deck: u32, beats: f32) -> f32 {
        if self.sample_rate == 0 {
            return 0.0;
        }

        let (start, end) = self.beat_roll_region(deck, beats);

        (end - start) as f32 / self.sample_rate as f32
    }

    /// Read the hidden playhead of the decks that run in the slip mode.
    ///
    /// The tick of the interface calls it; the hidden playhead is the
    /// place where the deck resumes, so the interface shows it.
    pub(super) fn refresh_slip_frames(&mut self) {
        let Some(engine) = self.engine.clone() else {
            return;
        };

        for index in 0..self.decks.len() {
            let deck = index as u32;
            if !self.deck(deck).slip_enabled {
                continue;
            }

            let frame = engine.slip_frame(deck);
            if let Some(slot) = self.deck_mut(deck) {
                slot.slip_frame = frame;
            }
        }
    }
}
