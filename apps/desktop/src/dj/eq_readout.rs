// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/eq_readout.rs — the readout of a band of the equaliser.
//!
//! The engine works with the linear gain of a band and turns it into
//! decibels when it builds the filter
//! (`engines/phairdj-audio/native/src/deck_chain.cpp`).  The readout
//! repeats that conversion, so the DJ reads "+3.0 dB" instead of the
//! linear factor "1.41" that means nothing at the booth.
//!
//! The gain of a band is never negative: the equaliser of a deck lifts
//! the low, the mid and the high band.  A gain of 1.0 is 0 dB.

/// The gain of a band that cuts the frequency completely.
pub const EQ_MIN_GAIN: f32 = 0.0;

/// The gain of a band in decibels.
///
/// A band that is cut completely has no decibel value: the answer is
/// negative infinity.
pub fn eq_gain_db(gain: f32) -> f32 {
    if gain <= EQ_MIN_GAIN {
        return f32::NEG_INFINITY;
    }

    20.0 * gain.log10()
}

/// The text the studio shows for a band of the equaliser.
///
/// The text carries the sign, so that a band at unity reads `+0.0 dB`
/// and never `0.0 dB`.
pub fn eq_gain_label(gain: f32) -> String {
    let decibels = eq_gain_db(gain);

    if decibels.is_infinite() {
        return "-∞ dB".to_string();
    }

    format!("{decibels:+.1} dB")
}
