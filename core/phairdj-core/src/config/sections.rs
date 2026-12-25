// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The sections of the settings document.
//!
//! The structs of this module describe the *shape* of the settings
//! file: the top-level [`Settings`] and the section of every
//! subsystem.  They carry no behaviour beyond their defaults; the
//! loading, the merging and the writing of the document live in the
//! parent module.
//!
//! Every default value comes from the constants of the configuration
//! (`config/`), so that a value exists in exactly one place.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::auto_gain::{AUTO_GAIN_DEFAULT_HEADROOM_DBFS, AUTO_GAIN_DEFAULT_TARGET_LUFS};
use super::crossfader_curve::CrossfaderCurve;
use super::drawer_state::{DeckDrawerState, StudioDrawerState};
use super::fallback_bpm::FALLBACK_BPM_DEFAULT;
use super::meters::{
    CLIP_LATCH_SECONDS_DEFAULT, LIMITER_THRESHOLD_DBFS_DEFAULT, METER_FLOOR_DBFS_DEFAULT,
    PEAK_HOLD_SECONDS_DEFAULT,
};
use super::mixer::{
    MIXER_CUE_GAIN_DEFAULT, MIXER_CUE_MIX_DEFAULT, MIXER_CUE_SPLIT_DEFAULT,
    MIXER_MASTER_GAIN_DEFAULT,
};
use super::phase_zoom::PHASE_ZOOM_DEFAULT;
use super::pitch_range::DEFAULT_PITCH_RANGE_PCT;
use super::platter::PlatterSettings;
use super::time_display::{ENDING_SOON_SECONDS_DEFAULT, TIME_REMAINING_BY_DEFAULT};
use super::timing::{
    DOUBLE_CLICK_MS_DEFAULT, QUICK_LIBRARY_LIMIT_DEFAULT, SAVE_DEBOUNCE_MS_DEFAULT,
    STUDIO_TICK_MS_DEFAULT,
};

/// Top-level settings for PhairDJ.
///
/// The fields are grouped by subsystem (audio, library, ui, ...).
/// Each field has a `#[serde(default)]` so that a partial user file still
/// works - missing keys fall back to `Default::default()`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Revision of the settings schema this document belongs to.
    ///
    /// CORE-006 asks for a versioned configuration file. A file whose
    /// version the loader does not know is refused instead of being read
    /// with a guess.
    pub schema_version: u32,
    pub audio: AudioSettings,
    pub library: LibrarySettings,
    pub mixer: MixerSettings,
    pub platter: PlatterSettings,
    pub stems: StemsSettings,
    pub lyrics: LyricsSettings,
    pub ui: UiSettings,
    pub network: NetworkSettings,
}

/// The revision of the settings schema this build understands.
///
/// A settings file that declares a different version is refused; the
/// loader does not guess what an unknown version means (CORE-006).
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            audio: AudioSettings::default(),
            library: LibrarySettings::default(),
            mixer: MixerSettings::default(),
            platter: PlatterSettings::default(),
            stems: StemsSettings::default(),
            lyrics: LyricsSettings::default(),
            ui: UiSettings::default(),
            network: NetworkSettings::default(),
        }
    }
}

/// Audio engine configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// Audio output sample rate in Hz.  44100 or 48000 are common.
    pub sample_rate: u32,
    /// Frames per buffer.  Smaller = lower latency but higher CPU risk.
    pub buffer_size: u32,
    /// Output device name.  Empty string means "system default".
    pub output_device: String,
    /// Optional second device used for headphone cue output.
    pub cue_device: String,
    /// Vinyl-style pitch range in percent.  Default +-8 %.
    pub pitch_range_pct: f32,
    /// Whether the loudness based auto gain moves the trim of a deck.
    ///
    /// The auto gain brings a track to the target loudness when it is
    /// loaded; a user who mixes by ear switches it off.
    pub auto_gain_enabled: bool,
    /// The loudness the auto gain aims at, in LUFS.
    pub auto_gain_target_lufs: f32,
    /// The headroom the auto gain leaves below full scale, in dBFS.
    pub auto_gain_headroom_dbfs: f32,
    /// The tempo the studio assumes when a track has no analysed tempo.
    ///
    /// The beat roll and the beat jump need a tempo before the analysis
    /// is done; this value is used until then.  See
    /// [`super::fallback_bpm::FALLBACK_BPM_DEFAULT`].
    pub default_fallback_bpm: f32,
    /// The curve the crossfader follows (MIXER-003).
    ///
    /// The curve is the shape of the blend between the two decks.  A
    /// settings file of an older build does not name it; the loader then
    /// uses the constant-power curve.
    #[serde(default)]
    pub crossfader_curve: CrossfaderCurve,
    /// The lowest level the meter of the master shows, in dBFS.
    ///
    /// A level under this floor is shown as the floor: a meter that
    /// reads `-120` dBFS tells the DJ nothing.
    pub meter_floor_dbfs: f32,
    /// The level from which the limiter of the engine holds the peak back.
    pub limiter_threshold_dbfs: f32,
    /// The number of seconds the peak hold keeps a peak before it falls.
    pub peak_hold_seconds: f32,
    /// The number of seconds a clip stays visible in the meter.
    ///
    /// The latch keeps a clip that was over full scale visible long
    /// enough to be noticed between two tracks.
    pub clip_latch_seconds: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            sample_rate: 44_100,
            buffer_size: 128,
            output_device: String::new(),
            cue_device: String::new(),
            pitch_range_pct: DEFAULT_PITCH_RANGE_PCT,
            auto_gain_enabled: true,
            auto_gain_target_lufs: AUTO_GAIN_DEFAULT_TARGET_LUFS,
            auto_gain_headroom_dbfs: AUTO_GAIN_DEFAULT_HEADROOM_DBFS,
            default_fallback_bpm: FALLBACK_BPM_DEFAULT,
            crossfader_curve: CrossfaderCurve::default(),
            meter_floor_dbfs: METER_FLOOR_DBFS_DEFAULT,
            limiter_threshold_dbfs: LIMITER_THRESHOLD_DBFS_DEFAULT,
            peak_hold_seconds: PEAK_HOLD_SECONDS_DEFAULT,
            clip_latch_seconds: CLIP_LATCH_SECONDS_DEFAULT,
        }
    }
}

/// Local library settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LibrarySettings {
    /// Root folder the importer reads the music from.
    ///
    /// The setting stays what it always was: the first folder of the
    /// library.  A DJ who has more than one folder adds the others to
    /// [`Self::music_roots`].
    pub music_root: String,
    /// The other music folders of the library.
    ///
    /// The DJ adds a folder with the native dialog of the shell (Wave
    /// 51); the folder joins the list and is scanned like the first
    /// one.  The list is empty in a fresh installation.
    #[serde(default)]
    pub music_roots: Vec<PathBuf>,
    /// Root directory of the stem and analysis cache.
    ///
    /// The empty value means the platform cache directory, which the
    /// diagnostics view reports.  A user can point the cache somewhere else,
    /// for example onto a big external drive.
    pub cache_root: String,
    /// Follow symlinks when scanning folders.
    pub follow_symlinks: bool,
    /// Glob patterns for files to skip during scan.
    pub ignore_files: Vec<String>,
    /// Number of nightly database backup snapshots to keep.
    pub backup_count: u32,
    /// Maximum stem cache size in gigabytes before LRU pruning.
    pub stem_cache_gb: f32,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            music_root: String::from("~/Music"),
            music_roots: Vec::new(),
            cache_root: String::new(),
            follow_symlinks: false,
            ignore_files: vec!["*.tmp".into(), "*.part".into()],
            backup_count: 7,
            stem_cache_gb: 50.0,
        }
    }
}

impl LibrarySettings {
    /// Every music folder of the library, without duplicates.
    ///
    /// The music root of the setting comes first; the folders of the
    /// list follow.  A folder that is named twice is listed once, and a
    /// name that is empty is skipped.
    pub fn all_music_roots(&self) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = Vec::new();

        let primary = self.music_root.trim();
        if !primary.is_empty() {
            roots.push(PathBuf::from(primary));
        }

        for root in &self.music_roots {
            if root.as_os_str().is_empty() {
                continue;
            }
            if roots.iter().any(|known| known == root) {
                continue;
            }
            roots.push(root.clone());
        }

        roots
    }

    /// Add a music folder to the library.
    ///
    /// The folder becomes the music root when no root is set yet;
    /// otherwise it joins the list of the other folders.  A folder that
    /// is already part of the library is not added a second time.
    ///
    /// The answer tells the caller whether the folder was added.
    pub fn add_music_root(&mut self, path: &Path) -> bool {
        if path.as_os_str().is_empty() {
            return false;
        }

        if self.all_music_roots().iter().any(|known| known == path) {
            return false;
        }

        if self.music_root.trim().is_empty() {
            self.music_root = path.to_string_lossy().into_owned();
        } else {
            self.music_roots.push(path.to_path_buf());
        }

        true
    }

    /// Remove a music folder from the library.
    ///
    /// The answer tells the caller whether a folder was removed.
    pub fn remove_music_root(&mut self, path: &Path) -> bool {
        let mut removed = false;

        if Path::new(self.music_root.trim()) == path {
            self.music_root.clear();
            removed = true;
        }

        let before = self.music_roots.len();
        self.music_roots.retain(|root| root != path);
        removed || self.music_roots.len() != before
    }
}

/// The controls of the mixer the studio remembers.
///
/// The four controls are written into the settings file when the DJ
/// changes them, and they are read back at the start: the studio begins
/// with the mixer the DJ left (MIXER-002).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MixerSettings {
    /// True while the cue bus is split.
    ///
    /// Split: the left channel of the headphones carries the cue bus and
    /// the right channel carries the master bus.  Released: both channels
    /// carry the normal blend of the cue signal and the master signal.
    pub cue_split_enabled: bool,
    /// The blend of the cue bus, 0.0 = cue only, 1.0 = master only.
    ///
    /// The value is a decimal with three places, so that the file of
    /// the user shows `0.4` and not the digits of a binary fraction.
    pub cue_mix: f64,
    /// The gain of the cue bus, 0.0 … 1.5.
    pub cue_gain: f64,
    /// The gain of the master output, 0.0 … 1.0.
    pub master_gain: f64,
    /// The wait of the faders before the file of the user is written, in
    /// milliseconds.
    ///
    /// The wait is not a control of the mixer: it decides how often the
    /// file of the user is touched, and not what the mixer sounds like.
    pub save_debounce_ms: u32,
}

impl Default for MixerSettings {
    fn default() -> Self {
        Self {
            cue_split_enabled: MIXER_CUE_SPLIT_DEFAULT,
            cue_mix: MIXER_CUE_MIX_DEFAULT,
            cue_gain: MIXER_CUE_GAIN_DEFAULT,
            master_gain: MIXER_MASTER_GAIN_DEFAULT,
            save_debounce_ms: SAVE_DEBOUNCE_MS_DEFAULT,
        }
    }
}

impl MixerSettings {
    /// The controls with every value inside the range of the mixer.
    ///
    /// A file of an older build, or a file a user edited by hand, can
    /// carry a value the mixer cannot use; the value is pulled back into
    /// the range here, so that the studio never mixes with a value it
    /// cannot compare.
    pub fn sanitized(self) -> Self {
        Self {
            cue_split_enabled: self.cue_split_enabled,
            cue_mix: super::mixer::clamp_cue_mix(self.cue_mix),
            cue_gain: super::mixer::clamp_cue_gain(self.cue_gain),
            master_gain: super::mixer::clamp_master_gain(self.master_gain),
            save_debounce_ms: super::timing::clamp_save_debounce_ms(self.save_debounce_ms),
        }
    }
}

/// Stem separation settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StemsSettings {
    /// AI model to use.  "htdemucs" is the default.
    pub model: String,
    /// Number of stems (4 or 6).
    pub stem_count: u8,
    /// Whether to run analysis automatically on every import.
    pub auto_analyse: bool,
    /// Maximum parallel analysis jobs.
    ///
    /// `0` means "n_performance_cores - 1" (auto), which leaves one core
    /// free for real-time audio playback.
    pub max_parallel_jobs: u8,
}

impl Default for StemsSettings {
    fn default() -> Self {
        Self {
            model: String::from("htdemucs"),
            stem_count: 4,
            auto_analyse: true,
            max_parallel_jobs: 0,
        }
    }
}

/// Lyrics settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricsSettings {
    /// Allow fetching lyrics from the internet (opt-in).
    pub online_lookup: bool,
    /// Primary online service URL.
    pub online_service_url: String,
    /// Whisper model name for local alignment.
    pub whisper_model: String,
    /// Request timeout for online lookups in seconds.
    pub online_timeout_secs: u64,
}

impl Default for LyricsSettings {
    fn default() -> Self {
        Self {
            online_lookup: false,
            online_service_url: String::from("https://lrclib.net/api/get"),
            whisper_model: String::from("ggml-base.en"),
            online_timeout_secs: 5,
        }
    }
}

/// UI display settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    /// Target display refresh rate for waveform rendering (60 or 120).
    pub target_fps: u32,
    /// Default mode on startup: "classic", "stem", or "macro".
    pub default_mode: String,
    /// The number of seconds before the end of a track in which the deck
    /// warns (5.0 … 120.0 seconds).
    ///
    /// The value comes from the settings of the user; the studio shows it
    /// in the mixer and in the readout of the deck.
    pub ending_soon_seconds: f32,
    /// The mode the time readout of a deck starts with.
    ///
    /// `true` shows the time that is left, `false` the time that ran.
    /// The mode the DJ chooses in the session is written back here.
    pub time_remaining_mode: bool,
    /// The zoom factor of the phase waveform strip.
    ///
    /// The factor decides how many seconds the strip shows around the
    /// playhead of the decks.  It is one of the shipped levels
    /// (0.5x, 1x, 2x, 4x); a value that is not one of them is pulled to
    /// the nearest one (see [`super::phase_zoom::clamp_zoom_factor`]).
    ///
    /// The level the DJ chooses in the session is written back here.
    pub phase_zoom_factor: f32,
    /// The window of the double click, in milliseconds.
    ///
    /// The window is the time the two clicks of a double click may lie
    /// apart.  A click that lies outside the window is a single click.
    pub double_click_ms: u32,
    /// The interval of the tick of the studio, in milliseconds.
    ///
    /// The tick reads the engine, moves the macros forward and lets the
    /// meters fall.  A DJ on a slow machine can give the studio a
    /// longer tick, so that the CPU has room for the mixing.
    pub studio_tick_ms: u32,
    /// The number of tracks the quick library of the studio shows.
    ///
    /// The quick library is the list next to the decks; the panel of
    /// the library shows every track of the collection.
    pub quick_library_limit: usize,
    /// Whether the quick library of the studio starts expanded.
    ///
    /// The quick library stands compact by default, so that the decks,
    /// the mixer and the library fit into the window without a scroll.
    /// A DJ who browses the crates and the tracks may open it; the
    /// choice is written back here, so that the next start of the
    /// application shows the quick library the way it was left.
    pub quick_library_expanded: bool,
    /// The drawer of the deck A that the studio starts with.
    ///
    /// The drawer holds the secondary tools of the deck: the hot cue
    /// pads, the effect rack, the loops, the grid editor and the
    /// stems.  The state is a setting of the user, so that the next
    /// start of the application shows the drawer the way the DJ left
    /// it.
    pub deck_a_drawer: DeckDrawerState,
    /// The drawer of the deck B that the studio starts with.
    ///
    /// The state of the second deck is kept apart from the state of
    /// the first one, so that a DJ who works with both decks can leave
    /// a drawer open on each of them.
    pub deck_b_drawer: DeckDrawerState,
    /// The drawer of the studio that the application starts with.
    ///
    /// The drawer of the studio holds the performance sampler and the
    /// transition macros.  The state is a setting of the user, like the
    /// state of the drawers of the decks.
    pub studio_drawer: StudioDrawerState,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            target_fps: 60,
            default_mode: String::from("classic"),
            ending_soon_seconds: ENDING_SOON_SECONDS_DEFAULT,
            time_remaining_mode: TIME_REMAINING_BY_DEFAULT,
            phase_zoom_factor: PHASE_ZOOM_DEFAULT,
            double_click_ms: DOUBLE_CLICK_MS_DEFAULT,
            studio_tick_ms: STUDIO_TICK_MS_DEFAULT,
            quick_library_limit: QUICK_LIBRARY_LIMIT_DEFAULT,
            quick_library_expanded: false,
            deck_a_drawer: DeckDrawerState::DEFAULT,
            deck_b_drawer: DeckDrawerState::DEFAULT,
            studio_drawer: StudioDrawerState::DEFAULT,
        }
    }
}

impl UiSettings {
    /// The settings with every value inside the range of the interface.
    ///
    /// A file a user edited by hand can carry a window the interface
    /// cannot use; the value is pulled back into the range here.
    pub fn sanitized(self) -> Self {
        Self {
            double_click_ms: super::timing::clamp_double_click_ms(self.double_click_ms),
            studio_tick_ms: super::timing::clamp_studio_tick_ms(self.studio_tick_ms),
            quick_library_limit: super::timing::clamp_quick_library_limit(self.quick_library_limit),
            ..self
        }
    }
}

/// Network and privacy settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    /// Check for updates on startup (opt-in).
    pub update_check: bool,
}
