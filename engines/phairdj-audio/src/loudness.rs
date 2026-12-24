// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! loudness.rs — Loudness values and the auto-gain calculation.
//!
//! The measurement itself happens in the native engine (ITU-R BS.1770-4);
//! this module holds the values the analysis reports and the pure
//! calculation that turns them into a trim.  The calculation is pure, so
//! it can be tested without an audio file and without a device.

/// Target loudness of the auto gain, in LUFS.
///
/// -14 LUFS is the level a streaming service normalises to; a DJ set
/// played through a sound system should sit in the same range.
pub const AUTO_GAIN_TARGET_LUFS: f32 = -14.0;

/// Headroom the auto gain leaves below full scale, in dBFS.
///
/// The gain never pushes the true peak of a track above this level.
pub const AUTO_GAIN_PEAK_CEILING_DBFS: f32 = -1.0;

/// Lowest gain the auto gain applies (linear gain, about -12 dB).
///
/// It matches the range the engine accepts for the channel trim.
pub const AUTO_GAIN_TRIM_MIN: f32 = 0.25;

/// Highest gain the auto gain applies (linear gain, about +6 dB).
///
/// It matches the range the engine accepts for the channel trim.
pub const AUTO_GAIN_TRIM_MAX: f32 = 2.0;

/// The linear gain that brings a track to `target_lufs`.
///
/// The gain is the difference between the target and the measured
/// loudness, limited by two rules:
///
///   1. the true peak of the track may not rise above
///      `AUTO_GAIN_PEAK_CEILING_DBFS`, and
///   2. the gain stays inside `[AUTO_GAIN_TRIM_MIN, AUTO_GAIN_TRIM_MAX]`,
///      the range the engine accepts for the channel trim.
///
/// A measurement that is not a number (a track that was never analysed)
/// yields the neutral gain of 1.0.
pub fn recommended_trim_linear(integrated_lufs: f32, peak_dbfs: f32, target_lufs: f32) -> f32 {
    recommended_trim_linear_with_headroom(
        integrated_lufs,
        peak_dbfs,
        target_lufs,
        AUTO_GAIN_PEAK_CEILING_DBFS,
    )
}

/// The linear gain that brings a track to `target_lufs` with a given
/// headroom.
///
/// The function is the same as [`recommended_trim_linear`], but the
/// headroom is the one the user configured instead of the shipped
/// ceiling.  A headroom that is not a number falls back to the shipped
/// ceiling.
pub fn recommended_trim_linear_with_headroom(
    integrated_lufs: f32,
    peak_dbfs: f32,
    target_lufs: f32,
    headroom_dbfs: f32,
) -> f32 {
    if !integrated_lufs.is_finite() || !target_lufs.is_finite() {
        return 1.0;
    }

    let ceiling = if headroom_dbfs.is_finite() {
        headroom_dbfs
    } else {
        AUTO_GAIN_PEAK_CEILING_DBFS
    };

    let mut gain_db = target_lufs - integrated_lufs;

    // The headroom rule only applies when the peak is known.
    if peak_dbfs.is_finite() {
        let headroom_db = ceiling - peak_dbfs;
        gain_db = gain_db.min(headroom_db);
    }

    let gain = 10.0f32.powf(gain_db / 20.0);
    gain.clamp(AUTO_GAIN_TRIM_MIN, AUTO_GAIN_TRIM_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dB value of a linear gain.
    fn to_db(gain: f32) -> f32 {
        20.0 * gain.log10()
    }

    #[test]
    fn a_quiet_track_is_amplified_towards_the_target() {
        // The peak is low enough that the headroom does not limit the gain.
        let gain = recommended_trim_linear(-20.0, -20.0, AUTO_GAIN_TARGET_LUFS);
        assert!((to_db(gain) - 6.0).abs() < 0.01, "unexpected gain: {gain}");
    }

    #[test]
    fn the_headroom_limits_the_gain_of_a_loud_track() {
        // -6 dBFS peak: only 5 dB of gain fit below the -1 dBFS ceiling.
        let gain = recommended_trim_linear(-20.0, -6.0, AUTO_GAIN_TARGET_LUFS);
        assert!((to_db(gain) - 5.0).abs() < 0.01, "unexpected gain: {gain}");
    }

    #[test]
    fn a_loud_track_is_attenuated_towards_the_target() {
        let gain = recommended_trim_linear(-6.0, -1.0, AUTO_GAIN_TARGET_LUFS);
        assert!((to_db(gain) + 8.0).abs() < 0.01, "unexpected gain: {gain}");
    }

    #[test]
    fn the_gain_never_pushes_the_peak_over_the_ceiling() {
        // A track that is far too quiet but already close to full scale:
        // the headroom wins over the loudness.
        let gain = recommended_trim_linear(-30.0, -2.0, AUTO_GAIN_TARGET_LUFS);
        assert!(
            -2.0 + to_db(gain) <= AUTO_GAIN_PEAK_CEILING_DBFS + 0.001,
            "the peak ceiling must hold: {}",
            -2.0 + to_db(gain)
        );
    }

    #[test]
    fn the_gain_stays_inside_the_trim_range() {
        let loud = recommended_trim_linear(0.0, 0.0, AUTO_GAIN_TARGET_LUFS);
        assert_eq!(loud, AUTO_GAIN_TRIM_MIN);

        let quiet = recommended_trim_linear(-60.0, -60.0, AUTO_GAIN_TARGET_LUFS);
        assert_eq!(quiet, AUTO_GAIN_TRIM_MAX);
    }

    #[test]
    fn a_track_without_a_measurement_keeps_the_neutral_gain() {
        assert_eq!(
            recommended_trim_linear(f32::NAN, -6.0, AUTO_GAIN_TARGET_LUFS),
            1.0
        );
        assert_eq!(
            recommended_trim_linear(f32::INFINITY, -6.0, AUTO_GAIN_TARGET_LUFS),
            1.0
        );
        // An unknown peak leaves the headroom rule out; the loudness
        // alone decides the gain.
        assert!(recommended_trim_linear(-20.0, f32::NAN, AUTO_GAIN_TARGET_LUFS) > 1.0);
    }

    #[test]
    fn a_smaller_headroom_limits_the_gain_more() {
        // A peak of -6 dBFS leaves 5 dB below the shipped ceiling and
        // only 3 dB below a headroom of -3 dBFS.
        let shipped = recommended_trim_linear(-20.0, -6.0, AUTO_GAIN_TARGET_LUFS);
        let tighter =
            recommended_trim_linear_with_headroom(-20.0, -6.0, AUTO_GAIN_TARGET_LUFS, -3.0);

        assert!(
            (to_db(shipped) - 5.0).abs() < 0.01,
            "unexpected gain: {shipped}"
        );
        assert!(
            (to_db(tighter) - 3.0).abs() < 0.01,
            "unexpected gain: {tighter}"
        );
    }

    #[test]
    fn the_headroom_of_the_user_is_kept_inside_the_ceiling() {
        // A headroom that is not a number falls back to the shipped
        // ceiling instead of taking the peak over it.
        let gain =
            recommended_trim_linear_with_headroom(-30.0, -2.0, AUTO_GAIN_TARGET_LUFS, f32::NAN);

        assert!(
            -2.0 + to_db(gain) <= AUTO_GAIN_PEAK_CEILING_DBFS + 0.001,
            "the peak ceiling must hold: {}",
            -2.0 + to_db(gain)
        );
    }

    // -----------------------------------------------------------------------
    // The constants of the engine and the ones of the configuration
    // -----------------------------------------------------------------------

    /// The constants of the engine and the ones of the configuration must
    /// name the same values.
    ///
    /// The engine owns the calculation, the configuration owns the
    /// defaults the user sees.  When they drift apart, the auto gain of
    /// the interface would promise a level the engine does not deliver.
    #[test]
    fn the_constants_of_the_engine_match_the_configuration() {
        use phairdj_core::config::{
            AUTO_GAIN_DEFAULT_HEADROOM_DBFS, AUTO_GAIN_DEFAULT_TARGET_LUFS, AUTO_GAIN_TRIM_MAX,
            AUTO_GAIN_TRIM_MIN,
        };

        assert_eq!(AUTO_GAIN_TARGET_LUFS, AUTO_GAIN_DEFAULT_TARGET_LUFS);
        assert_eq!(AUTO_GAIN_PEAK_CEILING_DBFS, AUTO_GAIN_DEFAULT_HEADROOM_DBFS);
        assert_eq!(AUTO_GAIN_TRIM_MIN, AUTO_GAIN_TRIM_MIN);
        assert_eq!(AUTO_GAIN_TRIM_MAX, AUTO_GAIN_TRIM_MAX);
    }
}
