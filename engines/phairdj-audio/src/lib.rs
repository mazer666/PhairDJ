// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-engine-bridge — Safe Rust facade over the C++ phairdj_audio engine.
//!
//! The C++ engine is a shared library produced by `native/CMakeLists.txt`.
//! This crate provides a memory-safe Rust API that:
//!
//!  - Owns the engine handle (`Drop` calls `phairdj_engine_destroy`).
//!  - Validates indices and converts errors to typed `Error` values.
//!  - Hides all `unsafe` so that downstream crates never need to use it.
//!
//! Thread safety: `Engine` is `Send + Sync`.  All audio-control functions
//! are realtime-safe on the C++ side (atomics + lock-free buffers).
//!
//! The module layout mirrors the C ABI:
//!
//!  - `ffi` — raw `extern "C"` declarations; one of the places with
//!    `unsafe` (the others are `cue`, `fx`, `tempo`, `devices`, `slip`,
//!    `sampler`, `recorder` and `preview`).
//!  - `types` — public value types (`EngineConfig`, `EqBand`, `StereoLevels`,
//!    `BridgeError`, `TrackAnalysis`, waveform peak containers).
//!  - `mixer` — the M2 mixer chain: equaliser, filter, channel trim,
//!    smoothing, crossfader curve, panic mute, level meters, cue points,
//!    loop region, the read-back of the mixer state and offline rendering.
//!  - `cue` — the cue bus (AUDIO-009): cue source per deck, cue blend, cue
//!    gain and the cue render; the second place with `unsafe`.
//!  - `fx` — the DJ effects of a deck: the stereo echo/delay and the
//!    stereo reverb; the third place with `unsafe`.
//!  - `tempo` — the key lock (master tempo) of a deck: the tempo changes,
//!    the musical key survives; the fourth place with `unsafe`.
//!  - `devices` — the output devices: the enumeration of the available
//!    outputs, the selection of the device an engine plays through and the
//!    second output stream of the headphone cue bus; the fifth place with
//!    `unsafe`.
//!  - `slip` — the slip mode of a deck: the hidden playhead that survives a
//!    loop, a hot cue and a seek; the sixth place with `unsafe`.
//!  - `sampler` — the performance sampler: four stereo sample pads that are
//!    mixed into the master bus; the seventh place with `unsafe`.
//!  - `recorder` — the master mix recorder: the master output is captured
//!    lock-free and written to a WAV file by a writer thread; the eighth
//!    place with `unsafe`.
//!  - `preview` — the library preview: a track of the library is auditioned
//!    on the cue bus and on nothing else; the ninth place with `unsafe`.
//!  - `platter` — the jog bend and the vinyl brake of a deck: the bend
//!    multiplies the effective speed of the deck without touching its tempo
//!    ratio, the brake decelerates the deck to a stop; the tenth place with
//!    `unsafe`.
//!  - `analysis` — the M4 offline file analysis: tempo and beatgrid start
//!    of an audio file, without an engine instance.
//!  - `loudness` — the loudness values of the analysis and the auto-gain
//!    calculation that turns them into a trim.
//!  - `waveform` — the waveform of a file that is measured without a deck:
//!    the background worker measures the path it was given, so a deck that
//!    is loaded again meanwhile cannot change the result.

mod analysis;
mod cue;
mod devices;
mod ffi;
mod ffi_analysis;
mod fx;
mod loudness;
mod mixer;
mod platter;
mod preview;
mod recorder;
mod sampler;
mod slip;
mod tempo;
mod types;
mod waveform;

use std::ffi::CString;
use std::path::Path;
use std::sync::Mutex;

use tracing::{debug, warn};

pub use analysis::{analyse_file, analyse_file_key};
pub use devices::list_output_devices;
pub use loudness::{
    recommended_trim_linear, recommended_trim_linear_with_headroom, AUTO_GAIN_PEAK_CEILING_DBFS,
    AUTO_GAIN_TARGET_LUFS, AUTO_GAIN_TRIM_MAX, AUTO_GAIN_TRIM_MIN,
};
pub use mixer::DeckMixerState;
pub use types::{
    BridgeError, CrossfaderCurve, EngineConfig, EqBand, FileWaveform, RecordingStats, Result,
    StemWaveformPeaks, StereoLevels, TrackAnalysis, WaveformPeaks, CUE_SLOT_COUNT, EQ_BAND_COUNT,
    MAX_RENDER_FRAMES, SAMPLER_SLOT_COUNT,
};

// ---------------------------------------------------------------------------
// Engine wrapper
// ---------------------------------------------------------------------------

/// Serialises engine creation and destruction.
///
/// The native engine opens a PortAudio output stream on creation and
/// terminates the PortAudio runtime when that stream is closed.  PortAudio
/// is not safe for concurrent initialisation, so two threads that create an
/// engine at the same time would crash inside the native library.  The
/// native layer is out of the reach of this crate's change scope, therefore
/// the façade serialises the lifecycle calls that touch the PortAudio
/// runtime.
///
/// The lock is held only while an engine is created or destroyed, never
/// while audio is rendered, so it cannot affect the realtime path.
static ENGINE_LIFECYCLE_LOCK: Mutex<()> = Mutex::new(());

/// Take the engine lifecycle lock.
///
/// A poisoned lock (a previous holder panicked) is recovered instead of
/// propagated: the lock only guards the PortAudio runtime, and refusing to
/// create an engine because of an unrelated panic would be worse than
/// continuing.
fn lifecycle_guard() -> std::sync::MutexGuard<'static, ()> {
    ENGINE_LIFECYCLE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Safe wrapper around the C++ audio engine.
pub struct Engine {
    pub(crate) handle: *mut ffi::PhairdjEngine,

    /// Sample rate of the engine; the recordings use the same rate.
    pub(crate) sample_rate: u32,
}

impl Engine {
    /// Create a new engine.  Opens the default audio output device.
    ///
    /// In headless environments (CI, sandbox) the engine is still created
    /// but `is_running()` returns false.  This lets tests run without a
    /// real audio device.
    pub fn new(config: EngineConfig) -> Result<Self> {
        let cfg = types::PhairdjEngineConfig {
            sample_rate: config.sample_rate,
            buffer_size: config.buffer_size,
            channel_count: config.channel_count,
        };
        // The lock serialises the PortAudio initialisation inside the native
        // engine; see ENGINE_LIFECYCLE_LOCK.
        let lifecycle_guard = lifecycle_guard();
        let handle = ffi::create(&cfg);
        drop(lifecycle_guard);
        let Some(handle) = handle else {
            return Err(BridgeError::CreateFailed);
        };
        debug!(?config, "Audio engine created");
        Ok(Self {
            handle,
            sample_rate: config.sample_rate,
        })
    }

    /// True if the audio output stream is running.
    pub fn is_running(&self) -> bool {
        ffi::is_running(self.handle)
    }

    /// Sample rate of the engine in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    // ----- Track loading -------------------------------------------------

    /// Load an audio file onto a deck.
    pub fn load(&self, deck: u32, path: &Path) -> Result<()> {
        check_deck(deck)?;
        let path_str = path.to_string_lossy();
        let cpath = CString::new(path_str.as_ref()).map_err(|_| BridgeError::BadPath)?;
        // SAFETY: handle non-null; path is a valid CString for the call duration.
        let res = ffi::load(self.handle, deck, &cpath);
        types::check_result(res)
    }

    /// Load 4 separated stems onto a deck.
    pub fn load_stems(&self, deck: u32, path_main: &Path, stems: &[&Path; 4]) -> Result<()> {
        check_deck(deck)?;
        let pm =
            CString::new(path_main.to_string_lossy().as_ref()).map_err(|_| BridgeError::BadPath)?;
        let pv =
            CString::new(stems[0].to_string_lossy().as_ref()).map_err(|_| BridgeError::BadPath)?;
        let pd =
            CString::new(stems[1].to_string_lossy().as_ref()).map_err(|_| BridgeError::BadPath)?;
        let pb =
            CString::new(stems[2].to_string_lossy().as_ref()).map_err(|_| BridgeError::BadPath)?;
        let po =
            CString::new(stems[3].to_string_lossy().as_ref()).map_err(|_| BridgeError::BadPath)?;

        let res = ffi::load_stems(self.handle, deck, &pm, &pv, &pd, &pb, &po);
        types::check_result(res)
    }

    // ----- Transport -----------------------------------------------------

    pub fn play(&self, deck: u32) -> Result<()> {
        check_deck(deck)?;
        types::check_result(ffi::play(self.handle, deck))
    }

    pub fn pause(&self, deck: u32) -> Result<()> {
        check_deck(deck)?;
        types::check_result(ffi::pause(self.handle, deck))
    }

    pub fn seek(&self, deck: u32, position_frames: u64) -> Result<()> {
        check_deck(deck)?;
        types::check_result(ffi::seek(self.handle, deck, position_frames))
    }

    pub fn position(&self, deck: u32) -> u64 {
        if check_deck(deck).is_err() {
            return 0;
        }
        ffi::position(self.handle, deck)
    }

    // ----- Status --------------------------------------------------------

    pub fn is_playing(&self, deck: u32) -> bool {
        if check_deck(deck).is_err() {
            return false;
        }
        ffi::is_playing(self.handle, deck)
    }

    pub fn is_loaded(&self, deck: u32) -> bool {
        if check_deck(deck).is_err() {
            return false;
        }
        ffi::is_loaded(self.handle, deck)
    }

    // ----- BPM -----------------------------------------------------------

    /// Analyse PCM samples for BPM.  Blocks — call from a worker thread.
    pub fn analyse_bpm(&self, deck: u32, samples: &[f32], frame_count: u64) -> Result<()> {
        check_deck(deck)?;
        if samples.len() < (frame_count.saturating_mul(2)) as usize {
            return Err(BridgeError::InvalidArg);
        }
        let res = ffi::analyse_bpm(self.handle, deck, samples, frame_count);
        types::check_result(res)
    }

    pub fn get_bpm(&self, deck: u32) -> f32 {
        if check_deck(deck).is_err() {
            return 0.0;
        }
        ffi::get_bpm(self.handle, deck)
    }

    // ----- Tempo ratio ---------------------------------------------------

    /// Set the vinyl-style playback speed for a deck.
    ///
    /// `ratio` is clamped to [0.5, 2.0] in the C++ layer.
    /// 1.0 = normal speed, 1.05 = +5 %, 0.95 = −5 %.
    pub fn set_tempo_ratio(&self, deck: u32, ratio: f32) {
        if check_deck(deck).is_err() {
            return;
        }
        ffi::set_tempo_ratio(self.handle, deck, ratio)
    }

    /// Return the current tempo ratio for a deck (1.0 if unset).
    pub fn get_tempo_ratio(&self, deck: u32) -> f32 {
        if check_deck(deck).is_err() {
            return 1.0;
        }
        ffi::get_tempo_ratio(self.handle, deck)
    }

    /// Nudge the playback speed by a small delta (positive = faster).
    ///
    /// The new ratio is clamped to [0.5, 2.0].
    /// Typical delta: ±0.01 (1 %) per key-press.
    pub fn nudge_tempo(&self, deck: u32, delta: f32) {
        if check_deck(deck).is_err() {
            return;
        }
        let current = self.get_tempo_ratio(deck);
        let next = (current + delta).clamp(0.5, 2.0);
        self.set_tempo_ratio(deck, next);
    }

    // ----- Waveform analysis -----------------------------------------------

    /// Compute waveform peak data for a loaded deck.
    ///
    /// Does a fresh decode pass over the file.  Blocking — call from a
    /// worker thread, never from the audio callback or the UI thread.
    ///
    /// The deck can be loaded again while the pass runs, so the peaks may
    /// belong to the track that was on the deck before.  Measure a file
    /// without a deck with `Engine::compute_waveform_file` when the path of
    /// the file is known.
    ///
    /// Returns `(peaks_min, peaks_max)` where each Vec has `num_bins`
    /// elements.  `peaks_min[i]` is ≤ 0 and `peaks_max[i]` is ≥ 0.
    pub fn compute_waveform(&self, deck: u32, num_bins: u32) -> Result<WaveformPeaks> {
        check_deck(deck)?;
        if num_bins == 0 {
            return Err(BridgeError::InvalidArg);
        }

        let mut peaks_min = vec![0.0f32; num_bins as usize];
        let mut peaks_max = vec![0.0f32; num_bins as usize];

        let res =
            ffi::compute_waveform(self.handle, deck, num_bins, &mut peaks_min, &mut peaks_max);
        types::check_result(res)?;
        Ok(WaveformPeaks {
            peaks_min,
            peaks_max,
        })
    }

    pub fn compute_stem_waveforms(&self, deck: u32, num_bins: u32) -> Result<StemWaveformPeaks> {
        check_deck(deck)?;
        if num_bins == 0 {
            return Err(BridgeError::InvalidArg);
        }

        let mut vocals = vec![0.0f32; num_bins as usize];
        let mut drums = vec![0.0f32; num_bins as usize];
        let mut bass = vec![0.0f32; num_bins as usize];
        let mut other = vec![0.0f32; num_bins as usize];

        let res = ffi::compute_stem_waveforms(
            self.handle,
            deck,
            num_bins,
            &mut vocals,
            &mut drums,
            &mut bass,
            &mut other,
        );
        types::check_result(res)?;
        Ok(StemWaveformPeaks {
            vocals,
            drums,
            bass,
            other,
        })
    }

    /// Total frames in the currently-loaded file (0 if no file loaded).
    pub fn total_frames(&self, deck: u32) -> u64 {
        if check_deck(deck).is_err() {
            return 0;
        }
        ffi::total_frames(self.handle, deck)
    }

    /// Synchronise `deck`'s tempo to the opposite deck's BPM.
    ///
    /// Reads both BPMs, computes the required ratio, and applies it.
    /// Returns `Err` if either deck has no BPM data yet.
    pub fn sync_tempo(&self, deck: u32) -> Result<()> {
        check_deck(deck)?;
        let other = 1 - deck;
        let this_bpm = self.get_bpm(deck);
        let other_bpm = self.get_bpm(other);
        if this_bpm <= 0.0 || other_bpm <= 0.0 {
            warn!(deck, this_bpm, other_bpm, "sync_tempo: BPM not available");
            return Err(BridgeError::Internal);
        }
        let ratio = other_bpm / this_bpm;
        debug!(deck, ratio, "sync_tempo: applying ratio");
        self.set_tempo_ratio(deck, ratio);
        Ok(())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // The lock serialises the PortAudio teardown inside the native
        // engine; see ENGINE_LIFECYCLE_LOCK.
        let lifecycle_guard = lifecycle_guard();
        ffi::destroy(self.handle);
        self.handle = std::ptr::null_mut();
        drop(lifecycle_guard);
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Highest valid deck index (deck 0 = Deck A, deck 1 = Deck B).
pub(crate) const MAX_DECK_INDEX: u32 = 1;

pub(crate) fn check_deck(deck: u32) -> Result<()> {
    if deck > MAX_DECK_INDEX {
        warn!(deck, "deck index out of range");
        return Err(BridgeError::InvalidArg);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_deck_accepts_valid_indices() {
        assert!(check_deck(0).is_ok());
        assert!(check_deck(1).is_ok());
        assert!(check_deck(2).is_err());
        assert!(check_deck(99).is_err());
    }

    #[test]
    fn band_and_slot_counts_match_the_c_abi() {
        assert_eq!(EQ_BAND_COUNT, 3);
        assert_eq!(CUE_SLOT_COUNT, 8);
        assert_eq!(MAX_RENDER_FRAMES, 4096);
    }
}
