// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/filter_readout_tests.rs — the tests of the readout of the filter.
//!
//! The readout is what the DJ reads at the booth, so the tests hold it
//! to the mapping of the engine:
//!
//!   * a filter in the middle of the knob is bypassed and reads FLAT,
//!   * a sweep to the left is a low-pass that runs down to 50 Hz,
//!   * a sweep to the right is a high-pass that runs up to 20 kHz,
//!   * one click puts the filter back into the bypass position.

use super::filter_readout::{
    filter_cutoff_hz, filter_is_flat, filter_readout, FILTER_BYPASS_EPSILON, FILTER_HP_MIN_HZ,
    FILTER_MAX_HZ, FILTER_MIN_HZ,
};
use super::DjState;

// ---------------------------------------------------------------------------
// The corner frequency
// ---------------------------------------------------------------------------

#[test]
fn the_corner_frequency_follows_the_curve_of_the_engine() {
    // A sweep to the left is a low-pass that runs from 20 kHz down to
    // 50 Hz; the middle of the knob is the corner of the curve.
    assert!((filter_cutoff_hz(-1.0) - FILTER_MIN_HZ).abs() < 0.001);
    assert!((filter_cutoff_hz(-0.5) - 1_000.0).abs() < 0.5);

    // A sweep to the right is a high-pass that runs from 20 Hz up to
    // 20 kHz.
    assert!((filter_cutoff_hz(1.0) - FILTER_MAX_HZ).abs() < 0.001);
    assert!((filter_cutoff_hz(0.5) - 632.455_5).abs() < 0.5);
}

#[test]
fn the_corner_frequency_of_a_filter_outside_the_range_is_clamped() {
    assert!((filter_cutoff_hz(-4.0) - FILTER_MIN_HZ).abs() < 0.001);
    assert!((filter_cutoff_hz(4.0) - FILTER_MAX_HZ).abs() < 0.001);
}

#[test]
fn the_lowest_corner_frequency_of_the_high_pass_is_the_one_of_the_engine() {
    assert!((filter_cutoff_hz(0.0) - FILTER_HP_MIN_HZ).abs() < 0.001);
}

// ---------------------------------------------------------------------------
// The readout
// ---------------------------------------------------------------------------

#[test]
fn a_filter_in_the_middle_reads_flat() {
    assert_eq!(filter_readout(0.0), "FLAT");
    assert!(filter_is_flat(0.0));
}

#[test]
fn a_filter_within_the_margin_of_the_middle_reads_flat() {
    assert_eq!(
        filter_readout(FILTER_BYPASS_EPSILON),
        "FLAT",
        "the engine bypasses a filter within the margin"
    );
    assert_eq!(filter_readout(-FILTER_BYPASS_EPSILON), "FLAT");
}

#[test]
fn a_sweep_to_the_left_reads_as_a_low_pass() {
    assert_eq!(filter_readout(-0.5), "LPF 1.0kHz");
    assert_eq!(filter_readout(-1.0), "LPF 50 Hz");
}

#[test]
fn a_sweep_to_the_right_reads_as_a_high_pass() {
    assert_eq!(filter_readout(0.5), "HPF 632 Hz");
    assert_eq!(filter_readout(1.0), "HPF 20.0kHz");
}

#[test]
fn the_readout_names_the_kind_of_the_filter() {
    assert!(filter_readout(-0.5).starts_with("LPF"));
    assert!(filter_readout(0.5).starts_with("HPF"));
    assert!(!filter_readout(0.5).contains("LPF"));
}

// ---------------------------------------------------------------------------
// The reset
// ---------------------------------------------------------------------------

#[test]
fn one_click_puts_the_filter_back_into_the_bypass_position() {
    let mut state = DjState::without_engine();

    state.set_filter(0, -0.8);
    assert_eq!(state.deck(0).filter, -0.8);
    assert!(
        filter_readout(state.deck(0).filter).starts_with("LPF"),
        "a sweep to the left is a low-pass"
    );

    state.reset_filter(0);

    assert_eq!(state.deck(0).filter, 0.0);
    assert_eq!(filter_readout(state.deck(0).filter), "FLAT");
}

#[test]
fn a_reset_of_a_deck_that_does_not_exist_changes_nothing() {
    let mut state = DjState::without_engine();

    state.set_filter(0, 0.6);
    state.reset_filter(7);

    assert_eq!(state.deck(0).filter, 0.6);
}
