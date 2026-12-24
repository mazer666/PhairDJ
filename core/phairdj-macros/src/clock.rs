// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! clock.rs — the musical position of a deck, read from its samples.
//!
//! Requirements: MACRO-004 (the replay follows the clock of the deck).
//!
//! A macro is written in beats, and beats are a musical quantity: they
//! belong to the track that plays, not to the wall clock of the
//! machine.  A replay that counts the seconds of the interface drifts
//! away from the music as soon as the tick of the interface is late,
//! as soon as the machine is busy, or as soon as the DJ moves the
//! pitch fader of the deck.
//!
//! The engine knows the truth: the playhead of the deck is counted in
//! frames, and the frames run at the sample rate of the engine.  The
//! position of the deck in beats is therefore
//!
//! ```text
//! beats = (frames_now − frames_anchor) / sample_rate × bpm / 60
//! ```
//!
//! where `bpm` is the *effective* tempo of the deck: the tempo of the
//! track multiplied by the speed it is played at.  A pitch change
//! changes that tempo, so the macro follows the deck onto its new
//! grid instead of falling behind it.

use crate::config::BEATS_PER_BAR;

/// The number of beats that have passed between two positions of a
/// playhead.
///
/// The answer is never negative: a playhead that stands before its
/// anchor has not moved yet, and a macro that starts now must not see
/// the events of the past.  A sample rate of zero or a tempo that is
/// not a positive number yields no time at all, so that a broken
/// deck cannot make a macro jump.
pub fn beats_elapsed_from_frames(
    anchor_frame: u64,
    current_frame: u64,
    sample_rate: u32,
    bpm: f32,
) -> f64 {
    if sample_rate == 0 || !bpm.is_finite() || bpm <= 0.0 {
        return 0.0;
    }

    let frames = current_frame as i128 - anchor_frame as i128;
    if frames <= 0 {
        return 0.0;
    }

    let seconds = frames as f64 / sample_rate as f64;
    seconds * (bpm as f64) / 60.0
}

/// The clock of a deck, read from the engine.
///
/// The clock holds the three numbers the musical position needs: the
/// position of the playhead, the sample rate of the engine and the
/// effective tempo of the deck.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleClock {
    /// The position of the playhead, in frames of the engine.
    pub frames: u64,
    /// The sample rate of the engine.
    pub sample_rate: u32,
    /// The effective tempo of the deck: the tempo of the track
    /// multiplied by the speed it is played at.
    pub bpm: f32,
}

impl SampleClock {
    /// The number of beats that have passed since the anchor.
    pub fn beats_elapsed(&self, anchor_frame: u64) -> f64 {
        beats_elapsed_from_frames(anchor_frame, self.frames, self.sample_rate, self.bpm)
    }

    /// The number of bars that have passed since the anchor.
    pub fn bars_elapsed(&self, anchor_frame: u64) -> f64 {
        self.beats_elapsed(anchor_frame) / BEATS_PER_BAR as f64
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The sample rate of the tests.
    const RATE: u32 = 44_100;

    /// The tempo of the tests.
    const BPM: f32 = 120.0;

    #[test]
    fn a_beat_at_one_hundred_and_twenty_bpm_is_half_a_second() {
        // 120 bpm -> 0.5 s per beat -> 22050 frames at 44100 Hz.
        let beats = beats_elapsed_from_frames(0, 22_050, RATE, BPM);
        assert!((beats - 1.0).abs() < 1.0e-9, "unexpected beats: {beats}");
    }

    #[test]
    fn the_anchor_itself_is_the_beginning() {
        assert_eq!(beats_elapsed_from_frames(12_345, 12_345, RATE, BPM), 0.0);
    }

    #[test]
    fn a_playhead_before_its_anchor_does_not_move_back() {
        let beats = beats_elapsed_from_frames(22_050, 0, RATE, BPM);
        assert_eq!(beats, 0.0);
    }

    #[test]
    fn a_faster_tempo_counts_more_beats() {
        // The same frames are half a beat at 60 bpm and two beats at
        // 240 bpm.
        let slow = beats_elapsed_from_frames(0, 22_050, RATE, 60.0);
        let fast = beats_elapsed_from_frames(0, 22_050, RATE, 240.0);
        assert!((slow - 0.5).abs() < 1.0e-9, "unexpected beats: {slow}");
        assert!((fast - 2.0).abs() < 1.0e-9, "unexpected beats: {fast}");
    }

    #[test]
    fn the_pitch_of_a_deck_is_part_of_its_tempo() {
        // A deck that plays at 1.05 of its tempo has moved further in
        // the same time: the tempo of the deck is the tempo of the
        // track multiplied by the ratio.
        let frames = 22_050;
        let plain = beats_elapsed_from_frames(0, frames, RATE, BPM);
        let pitched = beats_elapsed_from_frames(0, frames, RATE, BPM * 1.05);
        assert!(
            (pitched - plain * 1.05).abs() < 1.0e-5,
            "unexpected beats: {pitched}"
        );
    }

    #[test]
    fn a_broken_sample_rate_or_tempo_yields_no_time() {
        assert_eq!(beats_elapsed_from_frames(0, 44_100, 0, BPM), 0.0);
        assert_eq!(beats_elapsed_from_frames(0, 44_100, RATE, 0.0), 0.0);
        assert_eq!(beats_elapsed_from_frames(0, 44_100, RATE, -120.0), 0.0);
        assert_eq!(beats_elapsed_from_frames(0, 44_100, RATE, f32::NAN), 0.0);
    }

    #[test]
    fn the_clock_of_a_deck_counts_the_same_beats() {
        let clock = SampleClock {
            frames: 22_050,
            sample_rate: RATE,
            bpm: BPM,
        };
        assert!((clock.beats_elapsed(0) - 1.0).abs() < 1.0e-9);
        assert!((clock.bars_elapsed(0) - 0.25).abs() < 1.0e-9);
    }

    #[test]
    fn the_clock_of_a_deck_is_read_from_its_anchor() {
        let clock = SampleClock {
            frames: 66_150,
            sample_rate: RATE,
            bpm: BPM,
        };
        // The anchor stands one beat later than the beginning.
        assert!((clock.beats_elapsed(22_050) - 2.0).abs() < 1.0e-9);
    }
}
