// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/auto_gain.rs — the settings of the loudness based auto gain.
//!
//! The auto gain brings a track to a target loudness: it measures the
//! track and moves the channel trim of the deck, so that two tracks
//! that were mastered differently play at the same level.
//!
//! The values live here, not in the interface: the studio, the settings
//! panel and the engine all read them from this module, so there is
//! only one place that knows the target of the auto gain.
//!
//! The defaults are the shipped ones of `config/defaults.toml`; a user
//! file without these keys keeps them (see the serde defaults of
//! [`AutoGainSettings`]).

use serde::{Deserialize, Serialize};

use super::AudioSettings;

/// The loudness the auto gain aims at, in LUFS.
///
/// -14 LUFS is the level a streaming service normalises to; a DJ set
/// played through a sound system should sit in the same range.
pub const AUTO_GAIN_DEFAULT_TARGET_LUFS: f32 = -14.0;

/// The headroom the auto gain leaves below full scale, in dBFS.
///
/// The gain never pushes the peak of a track above this level.
pub const AUTO_GAIN_DEFAULT_HEADROOM_DBFS: f32 = -1.0;

/// The quietest target the auto gain accepts, in LUFS.
pub const AUTO_GAIN_MIN_TARGET_LUFS: f32 = -24.0;

/// The loudest target the auto gain accepts, in LUFS.
pub const AUTO_GAIN_MAX_TARGET_LUFS: f32 = -6.0;

/// The smallest headroom the auto gain accepts, in dBFS.
pub const AUTO_GAIN_MIN_HEADROOM_DBFS: f32 = -6.0;

/// The largest headroom the auto gain accepts, in dBFS.
pub const AUTO_GAIN_MAX_HEADROOM_DBFS: f32 = 0.0;

/// The smallest gain the auto gain applies (linear gain, about -12 dB).
///
/// It matches the range the engine accepts for the channel trim.
pub const AUTO_GAIN_TRIM_MIN: f32 = 0.25;

/// The largest gain the auto gain applies (linear gain, about +6 dB).
///
/// It matches the range the engine accepts for the channel trim.
pub const AUTO_GAIN_TRIM_MAX: f32 = 2.0;

/// A target of the auto gain the user can choose.
///
/// The presets are the levels a DJ works with: the club, the stream and
/// the loud room.  The label is what the settings panel shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoGainPreset {
    /// The name of the preset.
    pub label: &'static str,
    /// The loudness the preset aims at, in LUFS.
    pub target_lufs: f32,
}

/// The targets the auto gain offers.
pub const AUTO_GAIN_PRESETS: [AutoGainPreset; 3] = [
    AutoGainPreset {
        label: "-14 LUFS Club",
        target_lufs: -14.0,
    },
    AutoGainPreset {
        label: "-16 LUFS Stream",
        target_lufs: -16.0,
    },
    AutoGainPreset {
        label: "-11 LUFS Loud",
        target_lufs: -11.0,
    },
];

/// The settings of the loudness based auto gain.
///
/// The struct is the single runtime shape of the auto gain: the audio
/// settings of the user file carry the three values, and the studio
/// works with this struct.
///
/// Every field has a serde default, so a user file that was written
/// before the auto gain existed still loads: the auto gain then works
/// with the shipped defaults.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoGainSettings {
    /// Whether the auto gain moves the trim when a track is loaded.
    pub enabled: bool,
    /// The loudness the auto gain aims at, in LUFS.
    pub target_lufs: f32,
    /// The headroom the auto gain leaves below full scale, in dBFS.
    pub headroom_dbfs: f32,
}

impl Default for AutoGainSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            target_lufs: AUTO_GAIN_DEFAULT_TARGET_LUFS,
            headroom_dbfs: AUTO_GAIN_DEFAULT_HEADROOM_DBFS,
        }
    }
}

impl AudioSettings {
    /// The auto gain settings of the audio settings.
    ///
    /// The values are brought into the range the auto gain accepts, so a
    /// hand-edited user file cannot ask for a target the engine refuses.
    pub fn auto_gain(&self) -> AutoGainSettings {
        AutoGainSettings {
            enabled: self.auto_gain_enabled,
            target_lufs: clamp_target_lufs(self.auto_gain_target_lufs),
            headroom_dbfs: clamp_headroom_dbfs(self.auto_gain_headroom_dbfs),
        }
    }
}

/// A target of the auto gain that is inside the accepted range.
///
/// A value that is not a number falls back to the shipped default.
pub fn clamp_target_lufs(target_lufs: f32) -> f32 {
    if !target_lufs.is_finite() {
        return AUTO_GAIN_DEFAULT_TARGET_LUFS;
    }

    target_lufs.clamp(AUTO_GAIN_MIN_TARGET_LUFS, AUTO_GAIN_MAX_TARGET_LUFS)
}

/// A headroom of the auto gain that is inside the accepted range.
///
/// A value that is not a number falls back to the shipped default.
pub fn clamp_headroom_dbfs(headroom_dbfs: f32) -> f32 {
    if !headroom_dbfs.is_finite() {
        return AUTO_GAIN_DEFAULT_HEADROOM_DBFS;
    }

    headroom_dbfs.clamp(AUTO_GAIN_MIN_HEADROOM_DBFS, AUTO_GAIN_MAX_HEADROOM_DBFS)
}

/// The preset that aims at the given target.
///
/// A target that no preset names has no preset: the user may have set
/// a target of their own in the settings file.
pub fn preset_for_target(target_lufs: f32) -> Option<AutoGainPreset> {
    AUTO_GAIN_PRESETS
        .iter()
        .copied()
        .find(|preset| (preset.target_lufs - target_lufs).abs() < f32::EPSILON)
}

/// The label of a measured loudness, as the interface shows it.
///
/// A measurement of `-11.4` LUFS reads `-11.4 LUFS`; a track that was
/// never measured reads `—`, so the interface never shows a number that
/// was not measured.
pub fn loudness_label(integrated_lufs: Option<f32>) -> String {
    match integrated_lufs {
        Some(value) if value.is_finite() => format!("{value:.1} LUFS"),
        _ => "—".to_string(),
    }
}

#[cfg(test)]
mod tests;
