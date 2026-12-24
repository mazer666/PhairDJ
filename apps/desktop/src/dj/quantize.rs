// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/quantize.rs — the quantize mode of a deck.
//!
//! The quantize mode snaps what the DJ places on the deck to the beats
//! of the beatgrid of the track: a hot cue point, the start of the auto
//! loop and the start of a beat-roll land on a beat of the grid instead
//! of where the playhead happens to stand (DECK-003, DECK-004).
//!
//! The mode belongs to the deck and it is engaged by default: a DJ who
//! plays with the grid expects the cue points of the deck to sit on the
//! beats.  A deck without a known tempo cannot be snapped, so the frame
//! stays where it is.
//!
//! The helpers are pure: they read a deck and return frames.  The
//! studio applies them where the places are set.

use super::beatgrid::to_rate;
use super::types::DeckState;
use super::{deck_label, DjState};

/// The state of the quantize mode of a deck that starts.
///
/// The mode is on: the cue points of a deck belong to the beats of the
/// grid as long as nobody says otherwise.
pub const QUANTIZE_ENABLED_BY_DEFAULT: bool = true;

impl DjState {
    /// Switch the quantize mode of a deck on or off.
    ///
    /// The mode belongs to the deck: the DJ can quantize the deck he
    /// plays with and leave the other deck where it is.  A deck that
    /// cannot be snapped — a track without a known tempo — keeps the
    /// mode, because the tempo can arrive later.
    pub(super) fn toggle_quantize(&mut self, deck: u32) {
        let Some(slot) = self.deck_at(deck as usize) else {
            return;
        };

        let enabled = !slot.quantize_enabled;

        if let Some(slot) = self.deck_mut(deck) {
            slot.quantize_enabled = enabled;
        }

        self.notice = Some(if enabled {
            format!(
                "The quantize mode of deck {} is on: the cue points land on the beats.",
                deck_label(deck)
            )
        } else {
            format!(
                "The quantize mode of deck {} is off: the cue points stay where the playhead is.",
                deck_label(deck)
            )
        });
    }
}

/// Snap a frame to the nearest beat of the beatgrid of a deck.
///
/// The frame is counted in the sample rate of the engine.  The grid of a
/// deck can live in another rate, so the frame is brought into the rate
/// of the grid before it is snapped and back into the rate of the
/// engine afterwards.
///
/// The nearest beat is the one with the shortest distance to the frame:
/// a frame before the middle of a beat snaps back, a frame after it
/// snaps forward.  A frame before the first beat of the grid snaps back
/// to the start of the track.
///
/// The frame stays where it is when the quantize mode of the deck is
/// released, when the tempo of the track is unknown and when the engine
/// has no sample rate to count in.  A snapped frame stays inside the
/// track.
pub(super) fn quantize_frame_to_beat(frame: u64, deck: &DeckState, sample_rate: u32) -> u64 {
    if !deck.quantize_enabled || deck.bpm <= 0.0 || sample_rate == 0 {
        return frame;
    }

    // The grid of a file can live in another sample rate than the
    // engine; the frame is counted in the rate of the grid before it is
    // snapped.
    let grid_rate = if deck.sample_rate > 0 {
        deck.sample_rate
    } else {
        sample_rate
    };

    // The first beat of the grid.  A deck without a beatgrid starts its
    // grid at the beginning of the track and uses the tempo of the
    // track for its steps.
    let first_beat = deck.first_beat_frame.unwrap_or(0);

    // The length of one beat of the grid, in the frames of the grid.
    let beat_frames = 60.0 / deck.bpm as f64 * grid_rate as f64;
    if beat_frames <= 0.0 {
        return frame;
    }

    let position = to_rate(frame, sample_rate, grid_rate);
    let beats = (position as f64 - first_beat as f64) / beat_frames;
    let snapped = first_beat as f64 + beats.round() * beat_frames;

    let snapped = to_rate(snapped.max(0.0).round() as u64, grid_rate, sample_rate);

    // The beat has to stay inside the track.
    if deck.total_frames == 0 {
        return snapped;
    }

    snapped.min(deck.total_frames.saturating_sub(1))
}

/// Move a region to the beatgrid of a deck.
///
/// The start of the region lands on a beat and the region keeps its
/// length: a loop of four beats is still a loop of four beats after the
/// quantize mode moved its start.
pub(super) fn quantize_region(
    deck: &DeckState,
    sample_rate: u32,
    region: (u64, u64),
) -> (u64, u64) {
    let (start, end) = region;
    let length = end.saturating_sub(start);

    let start = quantize_frame_to_beat(start, deck, sample_rate);

    let end = if deck.total_frames == 0 {
        start.saturating_add(length)
    } else {
        start.saturating_add(length).min(deck.total_frames)
    };

    (start, end.max(start))
}
