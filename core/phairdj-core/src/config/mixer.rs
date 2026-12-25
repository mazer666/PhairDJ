// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The controls of the mixer the studio remembers.
//!
//! The split cue, the blend of the cue bus, the gain of the cue bus and
//! the gain of the master output are settings of the user: the studio
//! writes them into the settings file, so that the next start of PhairDJ
//! begins with the mixer the DJ left.
//!
//! The defaults and the bounds live here, so that a value exists in
//! exactly one place.  The mixer of the desktop reads them, and the
//! settings file carries the same numbers.

/// The cue bus is not split at the start.
///
/// Released: the headphones carry the normal blend of the cue signal and
/// the master signal on both channels.
pub const MIXER_CUE_SPLIT_DEFAULT: bool = false;

/// The blend of the cue bus the mixer starts with.
///
/// Zero means that the headphones carry the cue signal only: the DJ hears
/// the deck that is cued and nothing else.
pub const MIXER_CUE_MIX_DEFAULT: f64 = 0.0;

/// The lowest blend of the cue bus.
pub const MIXER_CUE_MIX_MIN: f64 = 0.0;

/// The highest blend of the cue bus: the master output only.
pub const MIXER_CUE_MIX_MAX: f64 = 1.0;

/// The gain of the cue bus the mixer starts with.
///
/// The cue bus is a monitor path, so it starts a little below unity: the
/// headphones must not be louder than the room.
pub const MIXER_CUE_GAIN_DEFAULT: f64 = 0.8;

/// The lowest gain of the cue bus: the cue bus is muted.
pub const MIXER_CUE_GAIN_MIN: f64 = 0.0;

/// The highest gain of the cue bus.
///
/// The bound is the one of the engine: a cue bus above unity is possible
/// for a mixer that is turned down on the master side.
pub const MIXER_CUE_GAIN_MAX: f64 = 1.5;

/// The gain of the master output the mixer starts with.
pub const MIXER_MASTER_GAIN_DEFAULT: f64 = 1.0;

/// The lowest gain of the master output.
pub const MIXER_MASTER_GAIN_MIN: f64 = 0.0;

/// The highest gain of the master output.
pub const MIXER_MASTER_GAIN_MAX: f64 = 1.0;

/// Bring a blend of the cue bus into the range of the mixer.
pub fn clamp_cue_mix(value: f64) -> f64 {
    clamp(
        value,
        MIXER_CUE_MIX_DEFAULT,
        MIXER_CUE_MIX_MIN,
        MIXER_CUE_MIX_MAX,
    )
}

/// Bring the gain of the cue bus into the range of the mixer.
pub fn clamp_cue_gain(value: f64) -> f64 {
    clamp(
        value,
        MIXER_CUE_GAIN_DEFAULT,
        MIXER_CUE_GAIN_MIN,
        MIXER_CUE_GAIN_MAX,
    )
}

/// Bring the gain of the master output into the range of the mixer.
pub fn clamp_master_gain(value: f64) -> f64 {
    clamp(
        value,
        MIXER_MASTER_GAIN_DEFAULT,
        MIXER_MASTER_GAIN_MIN,
        MIXER_MASTER_GAIN_MAX,
    )
}

/// The value of a control of the session, as the settings file carries it.
///
/// The studio works with single precision numbers; the settings file
/// carries them as decimals with three places, so that a file the user
/// reads shows `0.4` and not the digits of a binary fraction.
pub fn setting_value(value: f32) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }

    (f64::from(value) * 1000.0).round() / 1000.0
}

/// Bring a value into a range.
///
/// A value that is not a number (a broken file, a division by zero) is
/// replaced by the fallback: the studio never mixes with a value it
/// cannot compare.
fn clamp(value: f64, fallback: f64, minimum: f64, maximum: f64) -> f64 {
    if value.is_finite() {
        value.clamp(minimum, maximum)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests;
