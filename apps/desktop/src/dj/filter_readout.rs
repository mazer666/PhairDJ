// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/filter_readout.rs — the readout of the channel filter of a deck.
//!
//! The filter of a deck is bipolar: the middle of the knob bypasses the
//! filter, the left half is a low-pass, the right half is a high-pass
//! (MIXER-002).  The engine maps the amount of the knob to a corner
//! frequency with an exponential curve:
//!
//!   * a sweep to the left is a low-pass that runs from 20 kHz down to
//!     50 Hz,
//!   * a sweep to the right is a high-pass that runs from 20 Hz up to
//!     20 kHz.
//!
//! The readout repeats that mapping in the interface, so the DJ reads
//! "LPF 1.0kHz" instead of a raw number that means nothing at the
//! booth.  The constants mirror the engine
//! (`engines/phairdj-audio/native/src/engine_defaults.hpp`): the
//! interface and the engine never disagree about the corner frequency.
//!
//! The engine has no tilt filter: a deck is either flat, low-pass or
//! high-pass, and the readout names exactly that.

/// The corner frequency of the low-pass at the top of the sweep.
pub const FILTER_MAX_HZ: f64 = 20_000.0;

/// The corner frequency of the low-pass at the bottom of the sweep.
pub const FILTER_MIN_HZ: f64 = 50.0;

/// The corner frequency of the high-pass at the bottom of the sweep.
pub const FILTER_HP_MIN_HZ: f64 = 20.0;

/// The amount that still counts as bypass.
///
/// The engine uses the same margin (`FILTER_BYPASS_EPSILON` in
/// `deck_chain.cpp`): a filter that stands within this margin of the
/// middle is not in the signal path at all.
pub const FILTER_BYPASS_EPSILON: f32 = 1.0e-4;

/// The corner frequency the engine uses for a given amount.
///
/// The amount is the bipolar value of the knob: negative values are a
/// low-pass, positive values are a high-pass.
pub fn filter_cutoff_hz(amount: f32) -> f64 {
    let amount = amount.clamp(-1.0, 1.0) as f64;

    if amount < 0.0 {
        FILTER_MAX_HZ * (FILTER_MIN_HZ / FILTER_MAX_HZ).powf(-amount)
    } else {
        FILTER_HP_MIN_HZ * (FILTER_MAX_HZ / FILTER_HP_MIN_HZ).powf(amount)
    }
}

/// True when the filter of a deck is in the bypass position.
///
/// A filter within the margin of the middle of the knob is bypassed:
/// the engine does not put it in the signal path.
pub fn filter_is_flat(amount: f32) -> bool {
    amount.abs() <= FILTER_BYPASS_EPSILON
}

/// The text the studio shows for the filter of a deck.
///
/// The text names the kind of the filter and its corner frequency:
///
///   * `FLAT` — the filter is bypassed,
///   * `LPF 1.0kHz` — a low-pass that lets the low frequencies through,
///   * `HPF 632 Hz` — a high-pass that lets the high frequencies through.
pub fn filter_readout(amount: f32) -> String {
    if filter_is_flat(amount) {
        return "FLAT".to_string();
    }

    let kind = if amount < 0.0 { "LPF" } else { "HPF" };

    format!("{kind} {}", format_frequency(filter_cutoff_hz(amount)))
}

/// A frequency as it is written in the readout.
///
/// A frequency below 1 kHz is written in whole hertz, a frequency above
/// it in kilo-hertz with one decimal: the readout stays short enough
/// for the row of the filter.  The value is rounded to hundredths
/// first, so that a corner frequency that lands on 1 kHz by a hair is
/// still written as a kilo-hertz value.
fn format_frequency(hertz: f64) -> String {
    let rounded = (hertz * 100.0).round() / 100.0;

    if rounded < 1_000.0 {
        format!("{rounded:.0} Hz")
    } else {
        format!("{:.1}kHz", rounded / 1_000.0)
    }
}
