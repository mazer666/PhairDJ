// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/fallback_bpm.rs — the tempo the studio assumes when it cannot
//! know the real one.
//!
//! Some controls need a tempo before the track was analysed: the beat
//! roll of a deck that has no beat grid yet, the beat jump of the
//! transport, the length of the beat roll in the interface.  Without an
//! analysed tempo the studio falls back to a fixed value, and that value
//! is a setting of the product, not a constant of a module.
//!
//! The default of 120 BPM is the tempo of the metronome of a club
//! mixer in the middle position; a user who works with slower material
//! raises it, a user who plays fast techno lowers it.
//!
//! The defaults are the shipped ones of `config/defaults.toml`; a user
//! file without this key keeps them (see the serde defaults of
//! [`super::AudioSettings`]).

use super::AudioSettings;

/// The tempo the studio assumes when the track has no analysed tempo.
pub const FALLBACK_BPM_DEFAULT: f32 = 120.0;

/// The slowest tempo the fallback accepts, in BPM.
pub const FALLBACK_BPM_MIN: f32 = 40.0;

/// The fastest tempo the fallback accepts, in BPM.
pub const FALLBACK_BPM_MAX: f32 = 240.0;

/// Brings a tempo into the range the fallback accepts.
///
/// A value that is not a number (NaN) becomes the default: the studio
/// must never calculate with a broken tempo.
pub fn clamp_fallback_bpm(bpm: f32) -> f32 {
    if !bpm.is_finite() {
        return FALLBACK_BPM_DEFAULT;
    }
    bpm.clamp(FALLBACK_BPM_MIN, FALLBACK_BPM_MAX)
}

impl AudioSettings {
    /// The tempo the studio assumes when the track has no analysed tempo.
    ///
    /// The value of the settings is brought into the accepted range, so
    /// that a hand-edited user file cannot make the studio calculate with
    /// an impossible tempo.
    pub fn fallback_bpm(&self) -> f32 {
        clamp_fallback_bpm(self.default_fallback_bpm)
    }
}
