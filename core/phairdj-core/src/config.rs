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
pub mod drawer_state;
pub mod fallback_bpm;
pub mod keymap;
mod keymap_intent;
pub mod meters;
pub mod mixer;
pub mod paths;
pub mod phase_zoom;
pub mod pitch_range;
pub mod platter;
pub mod schema;
pub mod sections;
pub mod time_display;
pub mod timing;

use std::path::{Path, PathBuf};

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
pub use drawer_state::{DeckDrawerState, StudioDrawerState};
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
pub use mixer::{
    clamp_cue_gain, clamp_cue_mix, clamp_master_gain, setting_value, MIXER_CUE_GAIN_DEFAULT,
    MIXER_CUE_GAIN_MAX, MIXER_CUE_GAIN_MIN, MIXER_CUE_MIX_DEFAULT, MIXER_CUE_MIX_MAX,
    MIXER_CUE_MIX_MIN, MIXER_CUE_SPLIT_DEFAULT, MIXER_MASTER_GAIN_DEFAULT, MIXER_MASTER_GAIN_MAX,
    MIXER_MASTER_GAIN_MIN,
};
pub use paths::{
    expand_home, library_database_path, resolve_user_settings_path, user_config_directory,
    user_config_file_path, user_recordings_dir, user_settings_path, SETTINGS_FILE_NAME,
};
pub use phase_zoom::{
    clamp_zoom_factor, zoom_in, zoom_label, zoom_out, zoom_window_seconds, PHASE_ZOOM_BASE_SECONDS,
    PHASE_ZOOM_DEFAULT, PHASE_ZOOM_LEVELS, PHASE_ZOOM_MAX, PHASE_ZOOM_MIN,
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
pub use sections::*;
pub use time_display::{
    clamp_ending_soon_seconds, ENDING_SOON_SECONDS_DEFAULT, ENDING_SOON_SECONDS_MAX,
    ENDING_SOON_SECONDS_MIN, TIME_REMAINING_BY_DEFAULT,
};
pub use timing::{
    clamp_double_click_ms, clamp_quick_library_limit, clamp_save_debounce_ms, clamp_studio_tick_ms,
    double_click_window, save_debounce, studio_tick_interval, DOUBLE_CLICK_MS_DEFAULT,
    DOUBLE_CLICK_MS_MAX, DOUBLE_CLICK_MS_MIN, QUICK_LIBRARY_LIMIT_DEFAULT, QUICK_LIBRARY_LIMIT_MAX,
    QUICK_LIBRARY_LIMIT_MIN, SAVE_DEBOUNCE_MS_DEFAULT, SAVE_DEBOUNCE_MS_MAX, SAVE_DEBOUNCE_MS_MIN,
    STUDIO_TICK_MS_DEFAULT, STUDIO_TICK_MS_MAX, STUDIO_TICK_MS_MIN,
};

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

    /// Every music folder of the library, with the home directory expanded.
    ///
    /// The folders are listed in the order of the settings: the music
    /// root first, the folders of the list after it.  A folder that
    /// points at the same place after the expansion is listed once.
    pub fn resolved_music_roots(&self) -> Result<Vec<PathBuf>> {
        let mut roots: Vec<PathBuf> = Vec::new();

        for root in self.library.all_music_roots() {
            let resolved = expand_home(&root.to_string_lossy())?;
            if roots.iter().any(|known| known == &resolved) {
                continue;
            }
            roots.push(resolved);
        }

        Ok(roots)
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

    /// Load the settings from the shipped defaults and from a user file
    /// the caller names.
    ///
    /// The file is given by the caller, so that a caller that must not
    /// read the configuration of the host — a test, for example — can
    /// point the loader at a file of its own.  The file is read the
    /// same way `load` reads the file of the user: it may be missing,
    /// and it may be sparse.
    pub fn load_with_user_file(defaults_path: Option<&Path>, user_path: &Path) -> Result<Self> {
        let settings = Settings::load_with_user_file(defaults_path, user_path)?;
        Ok(Config {
            settings,
            user_path: user_path.to_path_buf(),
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
pub(crate) fn write_private_file(path: &Path, contents: &str) -> Result<()> {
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
