// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/filter_readout_tests.rs — the tests of the readout of the filter.
//!
//! The readout is what the DJ reads at the booth, so the tests hold it
//! to the truth of the engine:
//!
//!   * the kind of the filter comes from the sweep of the knob,
//!   * the corner frequency comes from the engine, never from a second
//!     copy of the curve of the filter,
//!   * a filter that the engine bypasses reads FLAT,
//!   * one click puts the filter back into the bypass position.

use super::filter_readout::{filter_is_flat, filter_readout};
use super::DjState;

// ---------------------------------------------------------------------------
// The readout
// ---------------------------------------------------------------------------

#[test]
fn the_readout_names_the_kind_of_the_filter() {
    assert_eq!(filter_readout(-0.5, Some(1_000.0)), "LPF 1.0kHz");
    assert_eq!(filter_readout(0.5, Some(632.455_5)), "HPF 632 Hz");

    assert!(filter_readout(-0.5, Some(1_000.0)).starts_with("LPF"));
    assert!(filter_readout(0.5, Some(632.455_5)).starts_with("HPF"));
    assert!(!filter_readout(0.5, Some(632.455_5)).contains("LPF"));
}

#[test]
fn a_bypassed_filter_reads_flat() {
    assert_eq!(
        filter_readout(0.0, Some(0.0)),
        "FLAT",
        "the engine bypasses the filter in the middle of the knob"
    );
    assert!(filter_is_flat(0.0, Some(0.0)));
}

#[test]
fn a_filter_that_the_engine_bypasses_reads_flat() {
    // The engine reports a corner frequency of zero for a filter that
    // stands within the margin of the middle of the knob.
    assert_eq!(filter_readout(0.000_05, Some(0.0)), "FLAT");
    assert!(filter_is_flat(0.000_05, Some(0.0)));
}

#[test]
fn the_corner_frequency_comes_from_the_engine() {
    // The readout formats the number of the engine; it does not compute
    // a frequency of its own.
    assert_eq!(filter_readout(-0.5, Some(1_000.0)), "LPF 1.0kHz");
    assert_eq!(filter_readout(-1.0, Some(50.0)), "LPF 50 Hz");
    assert_eq!(filter_readout(0.5, Some(632.455_5)), "HPF 632 Hz");
    assert_eq!(filter_readout(1.0, Some(20_000.0)), "HPF 20.0kHz");
}

#[test]
fn a_frequency_below_one_kilohertz_is_written_in_whole_hertz() {
    assert_eq!(filter_readout(-1.0, Some(50.0)), "LPF 50 Hz");
    assert_eq!(filter_readout(0.5, Some(999.4)), "HPF 999 Hz");
}

#[test]
fn a_frequency_from_one_kilohertz_is_written_in_kilohertz() {
    assert_eq!(filter_readout(-0.5, Some(1_000.0)), "LPF 1.0kHz");
    assert_eq!(filter_readout(1.0, Some(20_000.0)), "HPF 20.0kHz");
}

#[test]
fn a_deck_without_an_engine_names_the_kind_without_a_frequency() {
    assert_eq!(filter_readout(-0.5, None), "LPF");
    assert_eq!(filter_readout(0.5, None), "HPF");
    assert_eq!(filter_readout(0.0, None), "FLAT");

    assert!(!filter_is_flat(-0.5, None));
    assert!(filter_is_flat(0.0, None));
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
        filter_readout(state.deck(0).filter, state.deck(0).filter_cutoff_hz).starts_with("LPF"),
        "a sweep to the left is a low-pass"
    );

    state.reset_filter(0);

    assert_eq!(state.deck(0).filter, 0.0);
    assert_eq!(
        filter_readout(state.deck(0).filter, state.deck(0).filter_cutoff_hz),
        "FLAT"
    );
}

#[test]
fn a_reset_of_a_deck_that_does_not_exist_changes_nothing() {
    let mut state = DjState::without_engine();

    state.set_filter(0, 0.6);
    state.reset_filter(7);

    assert_eq!(state.deck(0).filter, 0.6);
}
