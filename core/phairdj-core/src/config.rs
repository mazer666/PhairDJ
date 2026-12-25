// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Settings loader for PhairDJ.
///
/// # How settings work
///
/// There are two layers:
///   1. `config/defaults.toml` - shipped defaults, read-only at runtime.
///   2. `<app-support>/PhairDJ/settings.toml` - user overrides, written
///      when the user changes something in the Settings UI.
///
/// This module merges the two layers.  User values win over defaults.
/// Neither file is required; missing = use the other layer's values.
///
/// Every layer is validated against `config/schema.json`, so a typo in the
/// user file is reported instead of being silently ignored.  The schema is
/// embedded at compile time (see [`schema::EMBEDDED_SCHEMA`]) and can also
/// be loaded from disk for a validation run.
///
/// All constants (buffer sizes, paths, colours, ...) must come from here.
/// Hard-coding a value in business logic is a spec violation.
pub mod auto_gain;
pub mod crossfader_curve;
pub mod diagnostics;
pub mod fallback_bpm;
pub mod keymap;
pub mod meters;
pub mod paths;
pub mod pitch_range;
pub mod platter;
pub mod schema;
pub mod time_display;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use crate::{Error, Result};

pub use auto_gain::{
    clamp_headroom_dbfs, clamp_target_lufs, loudness_label, preset_for_target, AutoGainPreset,
    AutoGainSettings, AUTO_GAIN_DEFAULT_HEADROOM_DBFS, AUTO_GAIN_DEFAULT_TARGET_LUFS,
    AUTO_GAIN_MAX_HEADROOM_DBFS, AUTO_GAIN_MAX_TARGET_LUFS, AUTO_GAIN_MIN_HEADROOM_DBFS,
    AUTO_GAIN_MIN_TARGET_LUFS, AUTO_GAIN_PRESETS, AUTO_GAIN_TRIM_MAX, AUTO_GAIN_TRIM_MIN,
};
pub use crossfader_curve::CrossfaderCurve;
pub use diagnostics::{
    describe_permissions, diagnostic_report, diagnostics, ensure_private_dir, ensure_private_file,
    library_cache_root, refuse_symbolic_link, DiagnosticReport, Diagnostics, DirectoryPurpose,
    ResolvedDirectory,
};
pub use fallback_bpm::{
    clamp_fallback_bpm, FALLBACK_BPM_DEFAULT, FALLBACK_BPM_MAX, FALLBACK_BPM_MIN,
};
pub use keymap::{Binding, Deck, Intent, KeySpec, Keymap, EMBEDDED_KEYMAP};
pub use meters::{
    clamp_clip_latch_seconds, clamp_limiter_threshold_dbfs, clamp_meter_floor_dbfs,
    clamp_peak_hold_seconds, MeterSettings, CLIP_LATCH_SECONDS_DEFAULT, CLIP_LATCH_SECONDS_MAX,
    CLIP_LATCH_SECONDS_MIN, CLIP_THRESHOLD_DBFS, LIMITER_THRESHOLD_DBFS_DEFAULT,
    LIMITER_THRESHOLD_DBFS_MAX, LIMITER_THRESHOLD_DBFS_MIN, METER_AMBER_DBFS,
    METER_FLOOR_DBFS_DEFAULT, METER_FLOOR_DBFS_MAX, METER_FLOOR_DBFS_MIN, METER_RED_DBFS,
    METER_SCALE_LABELS, PEAK_HOLD_SECONDS_DEFAULT, PEAK_HOLD_SECONDS_MAX, PEAK_HOLD_SECONDS_MIN,
};
pub use paths::{
    expand_home, library_database_path, user_config_file_path, user_recordings_dir,
    user_settings_path,
};
pub use pitch_range::{
    next_pitch_range, sanitize_pitch_range, DEFAULT_PITCH_RANGE_PCT, MAX_PITCH_RANGE_PCT,
    MIN_PITCH_RANGE_PCT, PITCH_RANGE_OPTIONS,
};
pub use platter::{
    clamp_jog_bend_max, clamp_jog_bend_min, clamp_vinyl_brake_duration_ms, JogBendPreset,
    PlatterSettings, JOG_BEND_MAX_DEFAULT, JOG_BEND_MAX_FLOOR, JOG_BEND_MAX_LIMIT,
    JOG_BEND_MIN_CEILING, JOG_BEND_MIN_DEFAULT, JOG_BEND_MIN_LIMIT, JOG_BEND_NEUTRAL,
    VINYL_BRAKE_DURATION_MS_DEFAULT, VINYL_BRAKE_DURATION_MS_MAX, VINYL_BRAKE_DURATION_MS_MIN,
    VINYL_BRAKE_DURATION_OPTIONS,
};
pub use schema::{Schema, SchemaViolation, ValidationMode};
pub use time_display::{
    clamp_ending_soon_seconds, ENDING_SOON_SECONDS_DEFAULT, ENDING_SOON_SECONDS_MAX,
    ENDING_SOON_SECONDS_MIN, TIME_REMAINING_BY_DEFAULT,
};

// ---------------------------------------------------------------------------
// Settings struct - mirrors config/defaults.toml exactly.
// ---------------------------------------------------------------------------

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
    /// [`fallback_bpm::FALLBACK_BPM_DEFAULT`].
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
    pub music_root: String,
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
            cache_root: String::new(),
            follow_symlinks: false,
            ignore_files: vec!["*.tmp".into(), "*.part".into()],
            backup_count: 7,
            stem_cache_gb: 50.0,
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
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            target_fps: 60,
            default_mode: String::from("classic"),
            ending_soon_seconds: ENDING_SOON_SECONDS_DEFAULT,
            time_remaining_mode: TIME_REMAINING_BY_DEFAULT,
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

// ---------------------------------------------------------------------------
// Loader
// ---------------------------------------------------------------------------

impl Settings {
    /// Load the settings from the shipped defaults and the user override file.
    ///
    /// `defaults_path` points to `config/defaults.toml`.  Pass `None` to use
    /// only the built-in default values.
    ///
    /// A broken file is reported as an error that names the file and the key;
    /// the loader never panics.
    pub fn load(defaults_path: Option<&Path>) -> Result<Self> {
        let user_path = user_settings_path()?;
        Self::load_with_user_file(defaults_path, &user_path)
    }

    /// Load the settings from a defaults file and a specific user file.
    ///
    /// The user file may be sparse: only the keys it mentions are taken over,
    /// every other key keeps the value of the layer below.
    pub fn load_with_user_file(defaults_path: Option<&Path>, user_path: &Path) -> Result<Self> {
        let mut settings = Settings::default();
        let schema = Schema::embedded()?;

        if let Some(path) = defaults_path {
            if path.exists() {
                let document = read_settings_document(path)?;
                let violations = schema::validate_document(
                    &document,
                    &schema,
                    &path.display().to_string(),
                    ValidationMode::Sparse,
                );
                if let Some(violation) = violations.first() {
                    return Err(violation.clone().into_error());
                }
                merge_value(&mut settings, document)?;
                check_schema_version(&settings, path)?;
                debug!(?path, "Loaded shipped defaults");
            } else {
                warn!(
                    ?path,
                    "defaults.toml not found - using the built-in defaults"
                );
            }
        }

        if user_path.exists() {
            let document = read_settings_document(user_path)?;
            let violations = schema::validate_document(
                &document,
                &schema,
                &user_path.display().to_string(),
                ValidationMode::Sparse,
            );
            if let Some(violation) = violations.first() {
                return Err(violation.clone().into_error());
            }
            merge_value(&mut settings, document)?;
            check_schema_version(&settings, user_path)?;
            debug!(?user_path, "Merged the user settings");
        }

        Ok(settings)
    }

    /// Write the settings to the user settings file.
    pub fn save(&self) -> Result<()> {
        let path = user_settings_path()?;
        self.save_to(&path)
    }

    /// Write the settings to a specific file.
    ///
    /// The write is atomic (temporary file plus rename) and the file is
    /// created with the permissions SEC-004 demands.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            diagnostics::ensure_private_dir(parent)?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| Error::Settings(e.to_string()))?;
        let temporary = path.with_extension("toml.tmp");
        write_private_file(&temporary, &text)?;
        std::fs::rename(&temporary, path)?;
        Ok(())
    }

    /// Validate the settings against a schema file.
    ///
    /// The settings are complete, so every section and every property of the
    /// schema has to be present.
    pub fn validate_against_schema(&self, schema_path: &Path) -> Result<()> {
        let schema = Schema::from_path(schema_path)?;
        let document = self.to_toml_value()?;
        let file = schema_path.display().to_string();
        let violations =
            schema::validate_document(&document, &schema, &file, ValidationMode::Complete);
        match violations.first() {
            Some(violation) => {
                for additional in violations.iter().skip(1) {
                    warn!(violation = %additional, "Additional schema violation");
                }
                Err(violation.clone().into_error())
            }
            None => Ok(()),
        }
    }

    /// The settings as a TOML document.
    pub fn to_toml_value(&self) -> Result<toml::Value> {
        let text = toml::to_string(self).map_err(|e| Error::Settings(e.to_string()))?;
        toml::from_str(&text).map_err(Error::Toml)
    }

    /// The music root with the home directory expanded.
    pub fn resolved_music_root(&self) -> Result<PathBuf> {
        expand_home(&self.library.music_root)
    }

    /// The cache root with the home directory expanded.
    ///
    /// The empty value means the platform cache directory, so the platform
    /// location is returned in that case.
    pub fn resolved_cache_root(&self) -> Result<PathBuf> {
        let configured = self.library.cache_root.trim();
        if configured.is_empty() {
            return library_cache_root();
        }
        expand_home(configured)
    }
}

/// Loaded and merged settings together with the path they were read from.
pub struct Config {
    /// The merged settings.
    pub settings: Settings,
    /// Path to the user settings file (may or may not exist yet).
    pub user_path: PathBuf,
}

impl Config {
    /// Load settings from the shipped defaults file and the user override file.
    ///
    /// `defaults_path` points to `config/defaults.toml` (relative to the
    /// binary's resource dir).  Pass `None` to use only built-in `Default`
    /// values (useful in tests).
    pub fn load(defaults_path: Option<&Path>) -> Result<Self> {
        let user_path = user_settings_path()?;
        let settings = Settings::load_with_user_file(defaults_path, &user_path)?;
        Ok(Config {
            settings,
            user_path,
        })
    }

    /// Write the current settings to the user override file atomically.
    pub fn save(&self) -> Result<()> {
        self.settings.save_to(&self.user_path)
    }
}

// ---------------------------------------------------------------------------
// Merging
// ---------------------------------------------------------------------------

/// Merge a partial TOML string (user overrides) onto an existing Settings.
///
/// Fields absent from `text` are left unchanged so the user file can be
/// sparse.
#[cfg(test)]
fn merge_user_overrides(base: &mut Settings, text: &str) -> Result<()> {
    let user_value: toml::Value = toml::from_str(text)?;
    merge_value(base, user_value)
}

/// Refuse a settings document whose schema version this build does not know.
///
/// The version is the contract between the shipped file and the loader. An
/// unknown version is an error with a named cause, never a guess.
fn check_schema_version(settings: &Settings, path: &Path) -> Result<()> {
    if settings.schema_version == CURRENT_SCHEMA_VERSION {
        return Ok(());
    }

    Err(Error::Settings(format!(
        "{} declares the settings schema version {} but this build understands version {}",
        path.display(),
        settings.schema_version,
        CURRENT_SCHEMA_VERSION
    )))
}

/// Merge an already parsed TOML document onto the settings.
fn merge_value(base: &mut Settings, user_value: toml::Value) -> Result<()> {
    let base_text = toml::to_string(base).map_err(|e| Error::Settings(e.to_string()))?;
    let mut base_value: toml::Value = toml::from_str(&base_text)?;
    merge_toml(&mut base_value, user_value);
    *base = base_value
        .try_into()
        .map_err(|e: toml::de::Error| Error::Toml(e))?;
    Ok(())
}

/// Recursively merge `src` into `dst`.  Only present keys in `src` win.
fn merge_toml(dst: &mut toml::Value, src: toml::Value) {
    match (dst, src) {
        (toml::Value::Table(d), toml::Value::Table(s)) => {
            for (k, v) in s {
                merge_toml(d.entry(k).or_insert(toml::Value::Boolean(false)), v);
            }
        }
        (dst, src) => *dst = src,
    }
}

/// Read and parse a settings file.
///
/// A syntax error is reported with the name of the file and the position of
/// the error, never as a panic.
fn read_settings_document(path: &Path) -> Result<toml::Value> {
    let text = std::fs::read_to_string(path)?;
    toml::from_str(&text)
        .map_err(|e| Error::Settings(format!("invalid TOML in {}: {}", path.display(), e)))
}

/// Write a file that only the owning user may read.
fn write_private_file(path: &Path, contents: &str) -> Result<()> {
    use std::io::Write;

    // SEC-004 criterion 3: never write through a symbolic link.
    diagnostics::refuse_symbolic_link(path)?;

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(diagnostics::file_mode());
    }

    let mut file = options.open(path)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = diagnostics::file_mode();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;
