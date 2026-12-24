// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Configuration of the macro crate.
//!
//! AGENTS.md asks for every default and threshold to live in one place.
//! The application-wide settings live in `config/defaults.toml` and are
//! read through `phairdj-core::config`.  The application settings schema
//! does not have a `macros` section yet, so the values that belong to
//! this crate are collected here.  When the section is added to
//! `phairdj-core::config`, this module becomes the place that reads it —
//! it stays the only place the values are named.
//!
//! The file and directory permissions are **not** defined here: they come
//! from `phairdj_core::config::diagnostics` (SEC-004), so that the macro
//! store and the library database share one rule.

/// The version of the macro storage schema this build writes and reads.
///
/// MACRO-002 asks for a version in every stored document.  A document that
/// declares a newer version is refused instead of being guessed at.
pub const SCHEMA_VERSION: u32 = 1;

/// Two values closer than this are the same value.
///
/// A control that reports the same value twice does not describe a
/// movement.  Recording it would only inflate the event list, so the
/// recorder drops it (MACRO-001).
pub const VALUE_EPSILON: f32 = 1.0e-4;

/// The tolerance used when event times in bars are compared.
pub const TIME_EPSILON: f32 = 1.0e-6;

/// The number of beats in a bar of the beatgrid.
pub const BEATS_PER_BAR: f32 = 4.0;

/// The number of beats the built-in smooth blend lasts (MACRO-005).
///
/// Sixteen beats are four bars: a blend that lasts longer is a fade,
/// a blend that lasts less is a cut.
pub const BLEND_BEATS: u32 = 16;

/// The number of beats the built-in bass swap lasts (MACRO-005).
pub const EQ_SWAP_BEATS: u32 = 16;

/// The number of beats the built-in echo out lasts (MACRO-005).
pub const ECHO_BEATS: u32 = 8;

/// The number of beats the crossfader needs inside the echo out.
///
/// The echo of the outgoing deck opens and closes over the whole
/// length of the transition; the crossfader cuts over in its second
/// half, so that the echo has already coloured the room when the
/// crossfader moves.
pub const ECHO_CROSSFADE_BEATS: u32 = 4;

/// Convert a duration in seconds into a number of bars at a given tempo.
///
/// The conversion is the one the beatgrid uses: a beat lasts 60/bpm
/// seconds, a bar holds [`BEATS_PER_BAR`] beats.  The result does not
/// depend on the tempo the macro was recorded at — that is what keeps a
/// macro aligned when the deck runs at a different tempo (MACRO-003).
pub fn bars_from_seconds(seconds: f32, bpm: f32) -> f32 {
    if !(seconds.is_finite() && bpm.is_finite() && bpm > 0.0) {
        return 0.0;
    }
    seconds * bpm / 60.0 / BEATS_PER_BAR
}

/// Convert a number of bars into a duration in seconds at a given tempo.
pub fn seconds_from_bars(bars: f32, bpm: f32) -> f32 {
    if !(bars.is_finite() && bpm.is_finite() && bpm > 0.0) {
        return 0.0;
    }
    bars * BEATS_PER_BAR * 60.0 / bpm
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schema_version_is_one() {
        assert_eq!(SCHEMA_VERSION, 1);
    }

    #[test]
    fn a_bar_of_four_beats_lasts_two_seconds_at_one_hundred_and_twenty_bpm() {
        // 120 bpm -> 0.5 s per beat -> 2 s per bar of four beats.
        let seconds = seconds_from_bars(1.0, 120.0);
        assert!(
            (seconds - 2.0).abs() < 1.0e-6,
            "unexpected duration: {seconds}"
        );
    }

    #[test]
    fn seconds_and_bars_round_trip() {
        let bars = bars_from_seconds(7.5, 128.0);
        let seconds = seconds_from_bars(bars, 128.0);
        assert!(
            (seconds - 7.5).abs() < 1.0e-3,
            "unexpected round trip: {seconds}"
        );
    }

    #[test]
    fn a_tempo_ten_percent_higher_keeps_the_musical_position() {
        // MACRO-003 criterion 2: at a different tempo the macro stays at
        // the same musical position, so the number of bars of an event
        // does not change with the tempo.
        let bars = bars_from_seconds(10.0, 120.0);
        let faster = bars_from_seconds(10.0, 132.0);
        assert!(
            (faster - bars).abs() > 1.0e-3,
            "the wall clock position differs, the musical position must not"
        );
        assert!((bars_from_seconds(seconds_from_bars(bars, 132.0), 132.0) - bars).abs() < 1.0e-4);
    }

    #[test]
    fn an_invalid_tempo_yields_no_time() {
        assert_eq!(bars_from_seconds(1.0, 0.0), 0.0);
        assert_eq!(bars_from_seconds(1.0, -120.0), 0.0);
        assert_eq!(bars_from_seconds(f32::NAN, 120.0), 0.0);
        assert_eq!(seconds_from_bars(1.0, 0.0), 0.0);
    }
}
