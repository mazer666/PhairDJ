// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/filter_readout.rs — the readout of the channel filter of a deck.
//!
//! The filter of a deck is bipolar: the middle of the knob bypasses the
//! filter, the left half is a low-pass, the right half is a high-pass
//! (MIXER-002).
//!
//! The engine owns the curve of the filter: it maps the amount of the
//! knob to a corner frequency with an exponential curve
//! (`engines/phairdj-audio/native/src/deck_chain.cpp`) and reports the
//! frequency it really uses.  The readout formats that number, so that
//! the DJ reads "LPF 1.0kHz" instead of a raw number that means
//! nothing at the booth — and so that the interface and the engine can
//! never disagree about the corner frequency.  The module holds no
//! constant of the filter: a second copy of the curve would be a second
//! truth that drifts away from the engine.
//!
//! The engine has no tilt filter: a deck is either flat, low-pass or
//! high-pass, and the readout names exactly that.

/// The text of a filter that is not in the signal path.
const FLAT: &str = "FLAT";

/// The text the studio shows for the filter of a deck.
///
/// The text names the kind of the filter and its corner frequency:
///
///   * `FLAT` — the filter is bypassed,
///   * `LPF 1.0kHz` — a low-pass that lets the low frequencies through,
///   * `HPF 632 Hz` — a high-pass that lets the high frequencies through.
///
/// The kind comes from the sweep of the knob, the corner frequency from
/// the engine.  A deck without an engine has no corner frequency to
/// show: the readout names the kind alone.
pub fn filter_readout(amount: f32, cutoff_hz: Option<f32>) -> String {
    let kind = filter_kind(amount);

    match cutoff_hz {
        // The engine reports a corner frequency of zero when the filter
        // is bypassed: the readout says so instead of inventing one.
        Some(hertz) if hertz <= 0.0 => FLAT.to_string(),
        Some(hertz) => format!("{kind} {}", format_frequency(hertz)),
        None => kind.to_string(),
    }
}

/// True when the filter of a deck is in the bypass position.
///
/// The engine tells the truth about the bypass: a filter that stands
/// within the margin of the middle of the knob is not in the signal
/// path at all, and the engine reports a corner frequency of zero for
/// it.  A deck without an engine knows only the sweep of the knob.
pub fn filter_is_flat(amount: f32, cutoff_hz: Option<f32>) -> bool {
    match cutoff_hz {
        Some(hertz) => hertz <= 0.0,
        None => amount == 0.0,
    }
}

/// The kind of the filter of a deck.
///
/// The sweep of the knob is bipolar: a sweep to the left is a low-pass,
/// a sweep to the right is a high-pass.
fn filter_kind(amount: f32) -> &'static str {
    if amount < 0.0 {
        "LPF"
    } else if amount > 0.0 {
        "HPF"
    } else {
        FLAT
    }
}

/// A frequency as it is written in the readout.
///
/// A frequency below 1 kHz is written in whole hertz, a frequency above
/// it in kilo-hertz with one decimal: the readout stays short enough
/// for the row of the filter.  The value is rounded to hundredths
/// first, so that a corner frequency that lands on 1 kHz by a hair is
/// still written as a kilo-hertz value.
fn format_frequency(hertz: f32) -> String {
    let rounded = (hertz * 100.0).round() / 100.0;

    if rounded < 1_000.0 {
        format!("{rounded:.0} Hz")
    } else {
        format!("{:.1}kHz", rounded / 1_000.0)
    }
}
