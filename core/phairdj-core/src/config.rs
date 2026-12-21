// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Settings loader for PhairDJ.
///
/// # How settings work
///
/// There are two layers:
///   1. `config/defaults.toml` – shipped defaults, read-only at runtime.
///   2. `<app-support>/PhairDJ/settings.toml` – user overrides, written
///      when the user changes something in the Settings UI.
///
/// This module merges the two layers.  User values win over defaults.
/// Neither file is required; missing = use the other layer's values.
///
/// All constants (buffer sizes, paths, colours, …) must come from here.
/// Hard-coding a value in business logic is a spec violation.
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use crate::{Error, Result};

// ---------------------------------------------------------------------------
// Settings struct — mirrors config/defaults.toml exactly.
// ---------------------------------------------------------------------------

/// Top-level settings for PhairDJ.
///
/// The fields are grouped by subsystem (audio, library, ui, …).
/// Each field has a `#[serde(default)]` so that a partial user file still
/// works — missing keys fall back to `Default::default()`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub audio: AudioSettings,
    pub library: LibrarySettings,
    pub stems: StemsSettings,
    pub lyrics: LyricsSettings,
    pub ui: UiSettings,
    pub network: NetworkSettings,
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
    /// Vinyl-style pitch range in percent.  Default ±8 %.
    pub pitch_range_pct: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            sample_rate: 44_100,
            buffer_size: 128,
            output_device: String::new(),
            cue_device: String::new(),
            pitch_range_pct: 8.0,
        }
    }
}

/// Local library settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LibrarySettings {
    /// Root folder for relative path resolution.
    pub music_root: String,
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
    /// `0` means "n_performance_cores − 1" (auto), which leaves one core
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
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            target_fps: 60,
            default_mode: String::from("classic"),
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

/// Loaded and merged settings.
pub struct Config {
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
    pub fn load(defaults_path: Option<&std::path::Path>) -> Result<Self> {
        // Start from Rust's Default, so we always have every field.
        let mut settings = Settings::default();

        // Layer 1: shipped defaults.toml (if provided).
        if let Some(path) = defaults_path {
            if path.exists() {
                let text = std::fs::read_to_string(path)?;
                let from_file: Settings = toml::from_str(&text)?;
                settings = from_file;
                debug!(?path, "Loaded shipped defaults");
            } else {
                warn!(?path, "defaults.toml not found – using built-in defaults");
            }
        }

        // Layer 2: user overrides in app-support directory.
        let user_path = user_settings_path()?;
        if user_path.exists() {
            let text = std::fs::read_to_string(&user_path)?;
            // Parse as a partial TOML value and merge field-by-field so a
            // missing key in the user file keeps the default.
            merge_user_overrides(&mut settings, &text)?;
            debug!(?user_path, "Merged user settings");
        }

        Ok(Config {
            settings,
            user_path,
        })
    }

    /// Write the current settings to the user override file atomically.
    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.user_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text =
            toml::to_string_pretty(&self.settings).map_err(|e| Error::Settings(e.to_string()))?;
        // Atomic write via a temp file + rename.
        let tmp = self.user_path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &self.user_path)?;
        Ok(())
    }
}

/// Return the path to the user settings file, creating intermediate
/// directories if needed.
pub fn user_settings_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("io", "PhairDJ", "PhairDJ")
        .ok_or_else(|| Error::Settings("cannot determine app-support directory".into()))?;
    Ok(dirs.config_local_dir().join("settings.toml"))
}

/// Return the path to the local library database.
///
/// The database lives next to the user settings in the platform-local
/// application data directory. It is the single source of truth for the
/// imported tracks.
pub fn library_database_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("io", "PhairDJ", "PhairDJ")
        .ok_or_else(|| Error::Settings("cannot determine app-support directory".into()))?;
    Ok(dirs.data_local_dir().join("library.db"))
}

/// Merge a partial TOML string (user overrides) onto an existing Settings.
///
/// Fields absent from `text` are left unchanged so the user file can be
/// sparse.
fn merge_user_overrides(base: &mut Settings, text: &str) -> Result<()> {
    // Parse into a generic Value so we only overwrite present keys.
    let user_val: toml::Value = toml::from_str(text)?;
    let base_str = toml::to_string(base).map_err(|e| Error::Settings(e.to_string()))?;
    let mut base_val: toml::Value = toml::from_str(&base_str)?;
    merge_toml(&mut base_val, user_val);
    *base = base_val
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

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Text of the user override layer, if this machine happens to have one.
    ///
    /// The tests must not depend on the state of the developer machine, so
    /// the user layer is read explicitly instead of being ignored.
    fn user_layer_text() -> Option<String> {
        let path = user_settings_path().ok()?;
        if path.exists() {
            std::fs::read_to_string(path).ok()
        } else {
            None
        }
    }

    /// Recompute the expected result of a load: built-in defaults, then the
    /// shipped defaults file, then the user override layer.
    fn expected_settings(defaults_text: Option<&str>) -> Settings {
        let mut settings = Settings::default();
        if let Some(text) = defaults_text {
            merge_user_overrides(&mut settings, text).expect("defaults merge");
        }
        if let Some(text) = user_layer_text() {
            merge_user_overrides(&mut settings, &text).expect("user merge");
        }
        settings
    }

    #[test]
    fn defaults_are_sensible() {
        let cfg = Config::load(None).expect("load with no files");
        let s = &cfg.settings;
        // Audio defaults.
        assert_eq!(s.audio.sample_rate, 44_100);
        assert_eq!(s.audio.buffer_size, 128);
        // Library defaults.
        assert!(!s.library.follow_symlinks);
        assert_eq!(s.library.backup_count, 7);
        // Privacy defaults: network OFF by default.
        assert!(!s.lyrics.online_lookup);
        assert!(!s.network.update_check);
    }

    #[test]
    fn user_override_merges_correctly() {
        let user_toml = r#"
[audio]
buffer_size = 256
"#;
        let mut settings = Settings::default();
        merge_user_overrides(&mut settings, user_toml).expect("merge");
        // User value wins.
        assert_eq!(settings.audio.buffer_size, 256);
        // Unchanged field keeps default.
        assert_eq!(settings.audio.sample_rate, 44_100);
    }

    #[test]
    fn save_and_reload_is_roundtrip() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let path = dir.path().join("settings.toml");
        let mut cfg = Config::load(None).expect("load");
        // Mutate a value.
        cfg.settings.audio.buffer_size = 512;
        cfg = Config {
            settings: cfg.settings,
            user_path: path.clone(),
        };
        cfg.save().expect("save");
        // Reload.
        let text = std::fs::read_to_string(&path).expect("read");
        let mut reloaded = Settings::default();
        merge_user_overrides(&mut reloaded, &text).expect("merge");
        assert_eq!(reloaded.audio.buffer_size, 512);
    }

    #[test]
    fn merge_keeps_the_other_sections_untouched() {
        let mut settings = Settings::default();
        merge_user_overrides(&mut settings, "[audio]\nbuffer_size = 256\n").expect("merge");
        assert_eq!(settings.audio.buffer_size, 256);
        // Sections that the user did not mention keep their defaults.
        assert_eq!(settings.library.backup_count, 7);
        assert_eq!(settings.ui.target_fps, 60);
        assert_eq!(settings.stems.model, "htdemucs");
    }

    #[test]
    fn merge_overrides_values_in_every_section() {
        let user_toml = r#"
[audio]
sample_rate = 48000
[library]
backup_count = 3
[stems]
stem_count = 6
[lyrics]
online_timeout_secs = 30
[ui]
target_fps = 120
[network]
update_check = true
"#;
        let mut settings = Settings::default();
        merge_user_overrides(&mut settings, user_toml).expect("merge");
        assert_eq!(settings.audio.sample_rate, 48_000);
        assert_eq!(settings.library.backup_count, 3);
        assert_eq!(settings.stems.stem_count, 6);
        assert_eq!(settings.lyrics.online_timeout_secs, 30);
        assert_eq!(settings.ui.target_fps, 120);
        assert!(settings.network.update_check);
        // Untouched fields of the same sections keep their defaults.
        assert_eq!(settings.audio.buffer_size, 128);
        assert_eq!(settings.stems.max_parallel_jobs, 0);
    }

    #[test]
    fn merge_with_an_empty_document_keeps_the_defaults() {
        let mut settings = Settings::default();
        merge_user_overrides(&mut settings, "").expect("merge");
        assert_eq!(settings.audio.sample_rate, 44_100);
        assert_eq!(settings.library.backup_count, 7);
    }

    #[test]
    fn merge_rejects_invalid_toml() {
        let mut settings = Settings::default();
        let err = merge_user_overrides(&mut settings, "not = = toml").expect_err("must fail");
        assert!(matches!(err, Error::Toml(_)));
    }

    #[test]
    fn merge_rejects_a_value_of_the_wrong_type() {
        let mut settings = Settings::default();
        let err = merge_user_overrides(&mut settings, "[audio]\nbuffer_size = \"big\"\n")
            .expect_err("must fail");
        assert!(matches!(err, Error::Toml(_)));
    }

    #[test]
    fn merge_replaces_lists_instead_of_appending_them() {
        let mut settings = Settings::default();
        merge_user_overrides(&mut settings, "[library]\nignore_files = [\"*.tmp\"]\n")
            .expect("merge");
        assert_eq!(settings.library.ignore_files, vec!["*.tmp".to_string()]);
    }

    #[test]
    fn load_without_a_defaults_file_uses_the_built_in_defaults() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let missing = dir.path().join("no-such-defaults.toml");
        let cfg = Config::load(Some(&missing)).expect("load");
        assert_eq!(
            cfg.settings.audio.sample_rate,
            expected_settings(None).audio.sample_rate
        );
        assert_eq!(
            cfg.settings.library.backup_count,
            expected_settings(None).library.backup_count
        );
    }

    #[test]
    fn load_applies_the_defaults_file_and_then_the_user_layer() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let defaults_path = dir.path().join("defaults.toml");
        let text = "[library]\nbackup_count = 3\n[ui]\ntarget_fps = 120\n";
        std::fs::write(&defaults_path, text).expect("write defaults");

        let cfg = Config::load(Some(&defaults_path)).expect("load");
        let expected = expected_settings(Some(text));
        assert_eq!(
            cfg.settings.library.backup_count,
            expected.library.backup_count
        );
        assert_eq!(cfg.settings.ui.target_fps, expected.ui.target_fps);
        assert_eq!(cfg.settings.audio.sample_rate, expected.audio.sample_rate);
    }

    #[test]
    fn save_creates_the_missing_parent_directories() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let path = dir
            .path()
            .join("nested")
            .join("deeper")
            .join("settings.toml");
        let cfg = Config {
            settings: Settings::default(),
            user_path: path.clone(),
        };
        cfg.save().expect("save");
        assert!(path.exists(), "settings file must be written");
    }

    #[test]
    fn save_removes_its_temporary_file() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let path = dir.path().join("settings.toml");
        let cfg = Config {
            settings: Settings::default(),
            user_path: path.clone(),
        };
        cfg.save().expect("save");
        let temp = path.with_extension("toml.tmp");
        assert!(!temp.exists(), "the temporary file must be renamed away");
    }

    #[test]
    fn save_round_trips_all_sections() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let path = dir.path().join("settings.toml");
        let mut settings = Settings::default();
        settings.audio.buffer_size = 1024;
        settings.library.backup_count = 2;
        settings.stems.stem_count = 6;
        settings.lyrics.online_lookup = true;
        settings.ui.default_mode = "stem".into();
        settings.network.update_check = true;
        let cfg = Config {
            settings: settings.clone(),
            user_path: path.clone(),
        };
        cfg.save().expect("save");

        let text = std::fs::read_to_string(&path).expect("read");
        let mut reloaded = Settings::default();
        merge_user_overrides(&mut reloaded, &text).expect("merge");
        assert_eq!(reloaded.audio.buffer_size, 1024);
        assert_eq!(reloaded.library.backup_count, 2);
        assert_eq!(reloaded.stems.stem_count, 6);
        assert!(reloaded.lyrics.online_lookup);
        assert_eq!(reloaded.ui.default_mode, "stem");
        assert!(reloaded.network.update_check);
    }

    #[test]
    fn settings_round_trip_through_json() {
        let settings = Settings::default();
        let json = serde_json::to_string(&settings).expect("serialise");
        let back: Settings = serde_json::from_str(&json).expect("deserialise");
        assert_eq!(back.audio.sample_rate, settings.audio.sample_rate);
        assert_eq!(back.library.ignore_files, settings.library.ignore_files);
        assert_eq!(back.ui.default_mode, settings.ui.default_mode);
    }

    #[test]
    fn user_settings_path_points_at_settings_toml() {
        let path = user_settings_path().expect("user settings path");
        assert_eq!(path.file_name().expect("file name"), "settings.toml");
    }

    #[test]
    fn library_database_path_points_at_library_db() {
        let path = library_database_path().expect("library database path");
        assert_eq!(path.file_name().expect("file name"), "library.db");
    }

    #[test]
    fn library_database_is_not_the_settings_file() {
        let settings = user_settings_path().expect("user settings path");
        let database = library_database_path().expect("library database path");
        assert_ne!(settings, database);
    }
}
