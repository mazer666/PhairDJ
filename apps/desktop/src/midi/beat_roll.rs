// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/beat_roll.rs — the sizes of the beat-roll pads of a controller.
//!
//! The beat-roll of a deck has four pads: a quarter beat, a half beat, a
//! beat and two beats.  A pad of a controller names its size in quarter
//! beats, so that the size is a whole number; the studio counts the
//! beats of a roll in beats.

/// The sizes of the beat-roll pads of a controller, in quarter beats.
///
/// The sizes are the four pads of the studio: a quarter beat, a half
/// beat, a beat and two beats.
pub const BEAT_ROLL_QUARTER_BEATS: [u8; 4] = [1, 2, 4, 8];

/// The length of a quarter beat, in beats.
///
/// The size of a beat-roll pad is counted in quarter beats; the studio
/// counts the beats of a roll in beats.
pub const QUARTER_BEAT_IN_BEATS: f32 = 0.25;

/// The number of beats of a beat-roll pad.
///
/// Returns `None` for a size that the studio does not know, so that a
/// binding of an unknown size drives nothing.
pub fn beat_roll_beats(quarter_beats: u8) -> Option<f32> {
    if !BEAT_ROLL_QUARTER_BEATS.contains(&quarter_beats) {
        return None;
    }

    Some(quarter_beats as f32 * QUARTER_BEAT_IN_BEATS)
}

/// The name of a beat-roll pad in the interface.
pub fn beat_roll_size_label(quarter_beats: u8) -> &'static str {
    match quarter_beats {
        1 => "1/4B",
        2 => "1/2B",
        4 => "1B",
        8 => "2B",
        _ => "?",
    }
}
