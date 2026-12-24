// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/beat_counter.rs — the bar and beat counter of a deck.
//!
//! The counter answers the question a DJ asks while a track plays: in
//! which bar am I, and which beat of that bar is running now?
//!
//! The function is pure.  It reads a playhead, a sample rate and a
//! beatgrid and returns the numbers; it knows nothing about the engine
//! and nothing about the interface.  The studio and the interface read
//! the answer in the same way, and the tests can ask the question
//! without an audio device.
//!
//! Three rules hold:
//!
//!   * a deck without a known tempo has no bar and no beat — the answer
//!     is `None`, so the interface shows nothing instead of a wrong
//!     number;
//!   * the first beat of the grid is the downbeat of the first bar, so
//!     the bar that the grid starts in is bar one;
//!   * a playhead that lies before the first beat of the grid stands on
//!     that downbeat: the counter never counts backwards.

use super::beatgrid::to_rate;
use super::types::DeckState;

/// The number of beats in a bar of 4/4.
///
/// The counter counts the bars of 4/4, the time signature that the
/// dance music of the studio is written in.
pub const BEATS_PER_BAR: u8 = 4;

/// The place of a playhead in the beatgrid of a track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatPosition {
    /// The number of the bar, counted from the first bar of the grid.
    ///
    /// The first bar of the grid is bar one.
    pub bar_number: u32,
    /// The beat inside the bar: 1 … 4.
    pub beat_in_bar: u8,
    /// The place inside the beat: 0.0 is the beat itself, 1.0 is the
    /// beat that follows it.
    pub beat_phase: f32,
}

/// The place of a playhead in a beatgrid.
///
/// The playhead is counted in the frames of `sample_rate`; the first
/// beat of the grid is counted in the same rate.  A grid without a
/// known first beat is a grid that starts at the beginning of the
/// track: the tempo alone is enough to count the beats.
///
/// The answer is `None` when the tempo or the sample rate is missing:
/// a bar number that is guessed is worse than no bar number at all.
pub fn beat_position(
    position_frames: u64,
    sample_rate: u32,
    bpm: f32,
    first_beat_frame: Option<u64>,
) -> Option<BeatPosition> {
    if sample_rate == 0 || !bpm.is_finite() || bpm <= 0.0 {
        return None;
    }

    let first_beat = first_beat_frame.unwrap_or(0);

    // A playhead before the first beat of the grid stands on the
    // downbeat of the first bar.
    let position = position_frames.max(first_beat);

    let seconds = position as f64 / sample_rate as f64;
    let first_seconds = first_beat as f64 / sample_rate as f64;
    let beats = ((seconds - first_seconds) * bpm as f64 / 60.0).max(0.0);

    let whole_beats = beats.floor();
    let phase = beats - whole_beats;

    let beat_index = whole_beats as i64;
    let bar_number = (beat_index / BEATS_PER_BAR as i64 + 1) as u32;
    let beat_in_bar = (beat_index % BEATS_PER_BAR as i64 + 1) as u8;

    Some(BeatPosition {
        bar_number,
        beat_in_bar,
        beat_phase: phase as f32,
    })
}

/// The place of a deck in the beatgrid of the track it plays.
///
/// The playhead of a deck is counted in the frames of the engine, the
/// first beat of the grid in the frames of the file; the two are
/// brought into the same rate before they are counted together.
pub fn deck_beat_position(deck: &DeckState, engine_sample_rate: u32) -> Option<BeatPosition> {
    // The grid of a file can live in another sample rate than the
    // engine; without a known rate the rate of the engine is the best
    // guess available.
    let grid_rate = if deck.sample_rate > 0 {
        deck.sample_rate
    } else {
        engine_sample_rate
    };

    if grid_rate == 0 {
        return None;
    }

    let position = to_rate(deck.position_frames, engine_sample_rate, grid_rate);

    beat_position(position, grid_rate, deck.bpm, deck.first_beat_frame)
}
