// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/eq_readout_tests.rs — the tests of the readout of the equaliser.
//!
//! The engine builds the bands of the equaliser from a linear gain and
//! turns it into decibels; the readout repeats that conversion, so the
//! DJ reads the lift of a band in the unit the booth knows.

use super::eq_readout::{eq_gain_db, eq_gain_label};

// ---------------------------------------------------------------------------
// The gain of a band
// ---------------------------------------------------------------------------

#[test]
fn the_gain_of_a_band_is_twenty_times_the_logarithm() {
    assert!((eq_gain_db(1.0) - 0.0).abs() < 0.001);
    assert!((eq_gain_db(2.0) - 6.0206).abs() < 0.001);
    assert!((eq_gain_db(0.5) + 6.0206).abs() < 0.001);
}

#[test]
fn a_band_that_is_cut_completely_has_no_decibel_value() {
    assert!(eq_gain_db(0.0).is_infinite());
    assert!(eq_gain_db(0.0).is_sign_negative());
}

// ---------------------------------------------------------------------------
// The readout
// ---------------------------------------------------------------------------

#[test]
fn the_readout_of_a_band_reads_in_decibels() {
    assert_eq!(eq_gain_label(1.0), "+0.0 dB");
    assert_eq!(eq_gain_label(2.0), "+6.0 dB");
    assert_eq!(eq_gain_label(0.5), "-6.0 dB");
}

#[test]
fn a_band_that_is_cut_completely_says_so() {
    assert_eq!(eq_gain_label(0.0), "-∞ dB");
}

#[test]
fn the_readout_always_carries_a_sign() {
    assert!(eq_gain_label(1.0).starts_with('+'));
    assert!(eq_gain_label(0.5).starts_with('-'));
}
