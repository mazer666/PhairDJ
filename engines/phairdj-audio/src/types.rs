// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! types.rs — Public value types of the audio bridge.
//!
//! The types live in their own module so that `lib.rs` stays focused on the
//! `Engine` facade.  Every type here is owned by the Rust side; none of them
//! exposes a C++ type or a raw pointer.

use phairdj_core::Error as CoreError;
use thiserror::Error;

/// Number of equaliser bands per deck (mirrors `PHAIRDJ_EQ_BAND_COUNT`).
pub const EQ_BAND_COUNT: u32 = 3;

/// Number of cue slots per deck (mirrors `PHAIRDJ_CUE_SLOT_COUNT`).
pub const CUE_SLOT_COUNT: u32 = 8;

/// Largest block accepted by the renderer (mirrors `PHAIRDJ_MAX_RENDER_FRAMES`).
pub const MAX_RENDER_FRAMES: u32 = 4096;

/// Number of performance sampler pads (mirrors `PHAIRDJ_SAMPLER_SLOT_COUNT`).
pub const SAMPLER_SLOT_COUNT: u32 = 4;

/// Errors raised by the bridge.
#[derive(Debug, Error)]
pub enum BridgeError {
    /// The engine could not be created (no audio device, bad config).
    #[error("failed to create audio engine")]
    CreateFailed,

    /// A function argument was invalid (e.g. deck index out of range).
    #[error("invalid argument")]
    InvalidArg,

    /// The engine is not in a state where the operation is possible yet
    /// (e.g. jumping to a cue slot that holds no cue point).
    #[error("engine not ready")]
    NotReady,

    /// File loading or seeking failed.
    #[error("I/O error from engine")]
    Io,

    /// An unexpected internal error.
    #[error("engine internal error")]
    Internal,

    /// A path could not be converted to a C string (contains a NUL byte).
    #[error("invalid path: contains NUL byte")]
    BadPath,

    /// The requested output device does not exist.
    #[error("output device not found")]
    DeviceNotFound,
}

impl From<BridgeError> for CoreError {
    fn from(e: BridgeError) -> Self {
        CoreError::other(e.to_string())
    }
}

/// Convenience alias.
pub type Result<T> = std::result::Result<T, BridgeError>;

/// Result codes returned by fallible engine functions.
///
/// The discriminants mirror `PhairdjResult` of the C ABI header.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // discriminants are read across FFI; suppress lint
pub enum PhairdjResult {
    Ok = 0,
    InvalidArg = 1,
    NotReady = 2,
    Io = 3,
    Internal = 4,
}

/// Engine configuration passed to `phairdj_engine_create`.
///
/// The layout mirrors `PhairdjEngineConfig` of the C ABI header.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PhairdjEngineConfig {
    pub sample_rate: u32,
    pub buffer_size: u32,
    pub channel_count: u32,
}

/// Configuration for engine creation.
#[derive(Debug, Clone, Copy)]
pub struct EngineConfig {
    pub sample_rate: u32,
    pub buffer_size: u32,
    pub channel_count: u32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            sample_rate: 44_100,
            buffer_size: 128,
            channel_count: 2,
        }
    }
}

/// The three equaliser bands of a deck.
///
/// The discriminants are the band indices used by the C ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqBand {
    /// Low shelf band (100 Hz).
    Low = 0,
    /// Mid peak band (1 kHz).
    Mid = 1,
    /// High shelf band (10 kHz).
    High = 2,
}

impl EqBand {
    /// All bands, in ascending frequency order.
    pub const ALL: [EqBand; 3] = [EqBand::Low, EqBand::Mid, EqBand::High];

    /// The band index used by the C ABI.
    pub fn index(self) -> u32 {
        match self {
            EqBand::Low => 0,
            EqBand::Mid => 1,
            EqBand::High => 2,
        }
    }

    /// Translate a C ABI band index into an `EqBand`.
    pub fn from_index(index: u32) -> Option<Self> {
        match index {
            0 => Some(EqBand::Low),
            1 => Some(EqBand::Mid),
            2 => Some(EqBand::High),
            _ => None,
        }
    }
}

/// The curve the crossfader follows (MIXER-003).
///
/// The curve is described with the crossfader position in the −1 … +1
/// notation: −1 is Deck A, 0 the centre, +1 is Deck B.  The engine takes the
/// crossfader position in the 0.0 … 1.0 notation, so the two are related by
/// `position = (value + 1.0) * 0.5`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfaderCurve {
    /// Equal power (cos/sin): the perceived volume stays constant.
    ///
    /// This is the default of the engine.
    #[default]
    ConstantPower,

    /// Linear blend: deck A = 1 − t, deck B = t.
    Linear,

    /// Steep cut in the outer 12 % of the crossfader travel.
    ///
    /// A deck stays at unity until the outer region begins and is cut to
    /// silence there.  In the middle of the travel both decks are at unity.
    ScratchCut,
}

impl CrossfaderCurve {
    /// The numeric code the C ABI uses for this curve.
    pub fn code(self) -> i32 {
        match self {
            CrossfaderCurve::ConstantPower => 0,
            CrossfaderCurve::Linear => 1,
            CrossfaderCurve::ScratchCut => 2,
        }
    }

    /// Translate a code of the C ABI into a curve.
    ///
    /// A code the engine does not know falls back to the constant-power
    /// curve; the engine only ever reports the three known curves.
    pub fn from_code(code: i32) -> Self {
        match code {
            1 => CrossfaderCurve::Linear,
            2 => CrossfaderCurve::ScratchCut,
            _ => CrossfaderCurve::ConstantPower,
        }
    }

    /// All curves, in the order of their numeric codes.
    pub const ALL: [CrossfaderCurve; 3] = [
        CrossfaderCurve::ConstantPower,
        CrossfaderCurve::Linear,
        CrossfaderCurve::ScratchCut,
    ];
}

/// Peak levels of a stereo signal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoLevels {
    /// Peak amplitude of the left channel.
    pub left: f32,
    /// Peak amplitude of the right channel.
    pub right: f32,
}

impl StereoLevels {
    /// The level pair of a silent signal.
    pub const SILENT: StereoLevels = StereoLevels {
        left: 0.0,
        right: 0.0,
    };

    /// The higher of the two channel peaks.
    pub fn peak(self) -> f32 {
        self.left.max(self.right)
    }
}

/// Waveform peak data returned by `Engine::compute_waveform`.
///
/// Both vecs have the same length (`num_bins`).
/// `peaks_min[i]` ≤ 0, `peaks_max[i]` ≥ 0.
#[derive(Debug, Clone)]
pub struct WaveformPeaks {
    pub peaks_min: Vec<f32>,
    pub peaks_max: Vec<f32>,
}

/// Stem waveform peak data returned by `Engine::compute_stem_waveforms`.
#[derive(Debug, Clone)]
pub struct StemWaveformPeaks {
    pub vocals: Vec<f32>,
    pub drums: Vec<f32>,
    pub bass: Vec<f32>,
    pub other: Vec<f32>,
}

/// The waveform of a file that was measured without a deck.
///
/// Returned by `Engine::compute_waveform_file`.
#[derive(Debug, Clone)]
pub struct FileWaveform {
    /// The peaks of the file.
    pub peaks: WaveformPeaks,
    /// The sample rate the file was decoded at (its native rate).
    pub sample_rate: u32,
}

/// Result of an offline file analysis: tempo, beatgrid start and stream data.
///
/// The values come from the file itself; the analysis runs locally and
/// never touches the network.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackAnalysis {
    /// Estimated tempo in beats per minute.
    pub bpm: f32,
    /// Frame of the first detected beat, counted in frames of `sample_rate`.
    pub first_beat_frame: u64,
    /// Sample rate the analysis ran at (the native rate of the file).
    pub sample_rate: u32,
    /// Total number of frames of the analysed file.
    pub total_frames: u64,
    /// True when the tempo estimate is confident.
    pub reliable: bool,
    /// K-weighted integrated loudness of the file in LUFS (ITU-R BS.1770-4).
    ///
    /// `None` when the file could not be measured (for example when the
    /// analysis ran without the loudness meter).
    pub integrated_lufs: Option<f32>,
    /// Sample peak of the file in dBFS.
    pub peak_dbfs: Option<f32>,
    /// True peak of the file in dBFS (four times oversampled).
    pub true_peak_dbfs: Option<f32>,
}

/// The result of a master mix recording.
///
/// Returned by `Engine::stop_recording`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingStats {
    /// Frames written to the file.
    pub frames_written: u64,
    /// Frames the capture had to drop because the writer fell behind.
    pub dropped_frames: u64,
    /// Sample rate of the recording (the sample rate of the engine).
    pub sample_rate: u32,
}

/// Translate a native result code into a bridge error.
///
/// `PhairdjResult::Ok` carries no error; it is mapped to
/// `BridgeError::Internal` because the caller asked for an error value.
pub(crate) fn error_from_result(result: PhairdjResult) -> BridgeError {
    match result {
        PhairdjResult::Ok => BridgeError::Internal,
        PhairdjResult::InvalidArg => BridgeError::InvalidArg,
        PhairdjResult::NotReady => BridgeError::NotReady,
        PhairdjResult::Io => BridgeError::Io,
        PhairdjResult::Internal => BridgeError::Internal,
    }
}

/// Translate a native result code into a bridge error.
pub(crate) fn check_result(result: PhairdjResult) -> Result<()> {
    match result {
        PhairdjResult::Ok => Ok(()),
        other => Err(error_from_result(other)),
    }
}

/// Translate a raw result code of the C ABI into a bridge error.
///
/// The recorder functions of the C ABI return the result code as a plain
/// integer, so that the ABI stays free of the enum type.  A code the
/// facade does not know means that the native side and the facade
/// disagree; it is reported as an internal error instead of being guessed.
pub(crate) fn check_code(code: i32) -> Result<()> {
    match code {
        0 => Ok(()),
        1 => Err(BridgeError::InvalidArg),
        2 => Err(BridgeError::NotReady),
        3 => Err(BridgeError::Io),
        _ => Err(BridgeError::Internal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eq_band_indices_round_trip() {
        for band in EqBand::ALL {
            assert_eq!(EqBand::from_index(band.index()), Some(band));
        }
        assert_eq!(EqBand::from_index(3), None);
        assert_eq!(EqBand::from_index(99), None);
    }

    #[test]
    fn stereo_levels_peak_takes_the_larger_channel() {
        let levels = StereoLevels {
            left: 0.25,
            right: 0.75,
        };
        assert_eq!(levels.peak(), 0.75);
        assert_eq!(StereoLevels::SILENT.peak(), 0.0);
    }

    #[test]
    fn not_ready_result_maps_to_not_ready_error() {
        assert!(matches!(
            check_result(PhairdjResult::NotReady),
            Err(BridgeError::NotReady)
        ));
    }

    #[test]
    fn crossfader_curve_codes_round_trip() {
        for curve in CrossfaderCurve::ALL {
            assert_eq!(CrossfaderCurve::from_code(curve.code()), curve);
        }
        // The codes are the ones of the C ABI.
        assert_eq!(CrossfaderCurve::ConstantPower.code(), 0);
        assert_eq!(CrossfaderCurve::Linear.code(), 1);
        assert_eq!(CrossfaderCurve::ScratchCut.code(), 2);
        // An unknown code falls back to the default curve.
        assert_eq!(
            CrossfaderCurve::from_code(99),
            CrossfaderCurve::ConstantPower
        );
    }

    #[test]
    fn the_default_crossfader_curve_is_constant_power() {
        assert_eq!(CrossfaderCurve::default(), CrossfaderCurve::ConstantPower);
    }
}
