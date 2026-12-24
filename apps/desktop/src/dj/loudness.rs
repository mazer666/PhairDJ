// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/loudness.rs — the loudness measurement of a track.
//!
//! The engine measures the integrated loudness (LUFS), the peak and the
//! true peak of a track.  The studio keeps the measurement of the track
//! that is on a deck, so the auto gain can bring it to the target
//! loudness and the interface can show what was measured.
//!
//! The measurement is only as good as the analysis that produced it: a
//! track that was never analysed carries no measurement, and the auto
//! gain then leaves the trim of the deck alone.

use phairdj_audio::recommended_trim_linear_with_headroom;
use phairdj_core::config::{loudness_label, AutoGainSettings};

/// The loudness of a track, as the engine measured it.
///
/// Every value is `None` when the track was never analysed; a deck with
/// no measurement has nothing to match to the target.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LoudnessMeasurement {
    /// The integrated loudness of the track, in LUFS.
    pub integrated_lufs: Option<f32>,
    /// The peak of the track, in dBFS.
    pub peak_dbfs: Option<f32>,
    /// The true peak of the track, in dBFS.
    pub true_peak_dbfs: Option<f32>,
}

impl LoudnessMeasurement {
    /// A measurement without any value.
    pub fn none() -> Self {
        Self::default()
    }

    /// A measurement of a track that was analysed.
    pub fn new(
        integrated_lufs: Option<f32>,
        peak_dbfs: Option<f32>,
        true_peak_dbfs: Option<f32>,
    ) -> Self {
        Self {
            integrated_lufs,
            peak_dbfs,
            true_peak_dbfs,
        }
    }

    /// True when the track carries a measurement.
    ///
    /// Only the integrated loudness is needed for the auto gain; the
    /// peaks only limit the gain.
    pub fn is_measured(&self) -> bool {
        self.integrated_lufs
            .map(|value| value.is_finite())
            .unwrap_or(false)
    }

    /// The gain that brings the track to the target of the auto gain.
    ///
    /// The gain is `None` when the track was never measured: the auto
    /// gain never guesses a level.
    ///
    /// The peak of the track limits the gain: the headroom the user
    /// configured is never crossed, so a quiet track with a loud peak
    /// stays quiet.
    pub fn matching_gain(&self, settings: &AutoGainSettings) -> Option<f32> {
        let integrated_lufs = self.integrated_lufs?;
        if !integrated_lufs.is_finite() {
            return None;
        }

        // The true peak is the peak the listener hears; when it is
        // unknown, the plain peak is the next best limit.
        let peak = self
            .true_peak_dbfs
            .or(self.peak_dbfs)
            .filter(|value| value.is_finite())
            .unwrap_or(f32::NEG_INFINITY);

        Some(recommended_trim_linear_with_headroom(
            integrated_lufs,
            peak,
            settings.target_lufs,
            settings.headroom_dbfs,
        ))
    }

    /// The label of the measured loudness, as the interface shows it.
    pub fn label(&self) -> String {
        loudness_label(self.integrated_lufs)
    }
}
