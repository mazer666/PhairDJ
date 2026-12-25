// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Location provider and diagnostics data for PhairDJ.
//!
//! The application must never guess where its data lives: every path is
//! resolved through the platform conventions (PLATFORM-007) and reported in
//! the diagnostics view (DOC-004).
//!
//! The directories are created with the permissions SEC-004 demands:
//! directories are private to the owning user (0700) and files are written
//! with mode 0600.

use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::config::paths::SETTINGS_FILE_NAME;
use crate::config::Settings;
use crate::{Error, Result};

/// The organisation and application name used for every platform directory.
const ORGANISATION: &str = "PhairDJ";
const APPLICATION: &str = "PhairDJ";

/// The directory mode SEC-004 demands for directories holding user data.
#[cfg(unix)]
const DIRECTORY_MODE: u32 = 0o700;

/// The file mode SEC-004 demands for files holding user data.
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// What a resolved directory is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryPurpose {
    /// The directory that holds the user settings file.
    Settings,
    /// The directory that holds the library database.
    Library,
    /// The directory that holds the stem and analysis cache.
    Cache,
}

impl DirectoryPurpose {
    /// A short name for the purpose, used in the diagnostics view.
    pub fn label(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Library => "library",
            Self::Cache => "cache",
        }
    }
}

/// One resolved directory of the application.
#[derive(Debug, Clone)]
pub struct ResolvedDirectory {
    /// What the directory is used for.
    pub purpose: DirectoryPurpose,
    /// The absolute path of the directory.
    pub path: PathBuf,
    /// Whether the directory exists at the time of the query.
    pub exists: bool,
    /// The permissions of the directory as readable octal text, for example 0700.
    pub permissions: String,
}

impl ResolvedDirectory {
    /// Describe a directory on disk.
    pub fn new(purpose: DirectoryPurpose, path: &Path) -> Self {
        Self {
            purpose,
            path: path.to_path_buf(),
            exists: path.exists(),
            permissions: describe_permissions(path),
        }
    }
}

/// Everything the diagnostics view needs to show about the file locations.
#[derive(Debug, Clone)]
pub struct Diagnostics {
    /// The file the user settings are read from and written to.
    pub settings_path: PathBuf,
    /// The file the library database is stored in.
    pub library_database_path: PathBuf,
    /// The root directory of the stem and analysis cache.
    pub cache_root: PathBuf,
    /// The platform directory that holds the user settings.
    pub user_config_dir: PathBuf,
    /// The platform directory that holds the library database.
    pub user_data_dir: PathBuf,
    /// Every directory the application uses, with its state.
    pub directories: Vec<ResolvedDirectory>,
}

/// Resolve every path the application uses and create the directories.
///
/// The paths are the ones the application really uses: they come from the
/// platform conventions and from the user settings, they are never guessed.
/// Missing directories are created with the permissions SEC-004 demands.
pub fn diagnostics() -> Result<Diagnostics> {
    let dirs = project_dirs()?;

    let user_config_dir = dirs.config_local_dir().to_path_buf();
    let user_data_dir = dirs.data_local_dir().to_path_buf();

    ensure_private_dir(&user_config_dir)?;
    ensure_private_dir(&user_data_dir)?;

    let cache_root = library_cache_root()?;
    let settings_path = user_config_dir.join(SETTINGS_FILE_NAME);
    let library_database_path = user_data_dir.join("library.db");

    let directories = vec![
        ResolvedDirectory::new(DirectoryPurpose::Settings, &user_config_dir),
        ResolvedDirectory::new(DirectoryPurpose::Library, &user_data_dir),
        ResolvedDirectory::new(DirectoryPurpose::Cache, &cache_root),
    ];

    Ok(Diagnostics {
        settings_path,
        library_database_path,
        cache_root,
        user_config_dir,
        user_data_dir,
        directories,
    })
}

/// The root directory of the stem and analysis cache.
///
/// The directory is created when it does not exist.  The user can move the
/// cache with the library.cache_root setting; the empty value means the
/// platform cache directory.
pub fn library_cache_root() -> Result<PathBuf> {
    if let Some(configured) = configured_cache_root()? {
        ensure_private_dir(&configured)?;
        return Ok(configured);
    }

    let dirs = project_dirs()?;
    let root = dirs.cache_dir().to_path_buf();
    ensure_private_dir(&root)?;
    Ok(root)
}

/// The cache root the user configured, if there is one.
///
/// A broken user settings file does not stop the cache root from being
/// resolved: the platform default is used instead.
fn configured_cache_root() -> Result<Option<PathBuf>> {
    let user_path = match crate::config::user_settings_path() {
        Ok(path) => path,
        Err(_) => return Ok(None),
    };
    configured_cache_root_in(&user_path)
}

/// The cache root the user configured in a specific settings file.
pub(crate) fn configured_cache_root_in(user_path: &Path) -> Result<Option<PathBuf>> {
    if !user_path.exists() {
        return Ok(None);
    }
    let text = match std::fs::read_to_string(user_path) {
        Ok(text) => text,
        Err(_) => return Ok(None),
    };
    let document: toml::Value = match toml::from_str(&text) {
        Ok(document) => document,
        Err(_) => return Ok(None),
    };
    let configured = document
        .get("library")
        .and_then(|library| library.get("cache_root"))
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    match configured {
        Some(configured) => Ok(Some(crate::config::expand_home(&configured)?)),
        None => Ok(None),
    }
}

/// The platform directories of the application.
pub(crate) fn project_dirs() -> Result<ProjectDirs> {
    ProjectDirs::from("io", ORGANISATION, APPLICATION)
        .ok_or_else(|| Error::Settings("cannot determine the application directories".into()))
}

/// Create the directory if it is missing and make it private to the user.
///
/// SEC-004 asks for user data to be readable by the owner only. The helper
/// lives in the core so that every crate that writes user data uses the same
/// rule instead of inventing its own.
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    refuse_symbolic_link(path)?;

    if !path.exists() {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(DIRECTORY_MODE);
        }
        builder.create(path)?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(DIRECTORY_MODE))?;
    }

    Ok(())
}

/// Refuse a path that is a symbolic link.
///
/// A link in the place of a data file or of a data directory would send the
/// write to a target the application does not own. The refusal is a named
/// error, not a silent repair.
pub fn refuse_symbolic_link(path: &Path) -> Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(Error::Settings(format!(
            "{} is a symbolic link; refusing to use it",
            path.display()
        ))),
        _ => Ok(()),
    }
}

/// The permissions of a path as readable octal text, for example 0700.
///
/// The format is the same on every platform; platforms without POSIX
/// permissions report "unknown".
pub fn describe_permissions(path: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        match std::fs::metadata(path) {
            Ok(metadata) => format!("{:04o}", metadata.permissions().mode() & 0o7777),
            Err(_) => "unknown".to_string(),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        "unknown".to_string()
    }
}

/// The mode a user data file is created with.
#[cfg(unix)]
pub const fn file_mode() -> u32 {
    FILE_MODE
}

/// Make an existing file private to the user.
///
/// The file is created when it is missing. SEC-004 demands that user data —
/// the library database, the settings, the caches — is not readable by other
/// accounts of the machine.
pub fn ensure_private_file(path: &Path) -> Result<()> {
    // SEC-004 criterion 3: a symbolic link in the place of a data file is
    // refused. Writing through the link would change a file the application
    // does not own.
    refuse_symbolic_link(path)?;

    if !path.exists() {
        std::fs::File::create(path)?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(FILE_MODE))?;
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// The diagnostic report (DOC-004)
// ---------------------------------------------------------------------------

/// The diagnostic report of the application.
///
/// The report is a plain data structure: the shell renders it and the export
/// writes it as text. It never contains a track path and never contains
/// audio data.
#[derive(Debug, Clone)]
pub struct DiagnosticReport {
    /// The version of the application.
    pub version: String,
    /// The platform the application runs on.
    pub platform: String,
    /// The audio backend in use.
    pub audio_backend: String,
    /// The backend that would run the inference.
    pub inference_backend: String,
    /// The effective configuration, one line per value.
    pub settings: Vec<(String, String)>,
    /// The resolved data paths.
    pub paths: Vec<(String, String)>,
    /// The counts of the local library.
    pub library_counts: Vec<(String, String)>,
    /// Further remarks, for example what is not connected yet.
    pub notes: Vec<String>,
}

impl DiagnosticReport {
    /// The report as plain text.
    ///
    /// The text is what a user attaches to a bug report, so it names the
    /// values and nothing else.
    pub fn render(&self) -> String {
        let mut text = String::new();
        text.push_str("PhairDJ diagnostic report\n");
        text.push_str("========================\n\n");

        text.push_str(&format!("version: {}\n", self.version));
        text.push_str(&format!("platform: {}\n", self.platform));
        text.push_str(&format!("audio backend: {}\n", self.audio_backend));
        text.push_str(&format!("inference backend: {}\n", self.inference_backend));

        text.push_str("\nconfiguration\n-------------\n");
        for (key, value) in &self.settings {
            text.push_str(&format!("{key}: {value}\n"));
        }

        text.push_str("\ndata paths\n---------\n");
        for (key, value) in &self.paths {
            text.push_str(&format!("{key}: {value}\n"));
        }

        text.push_str("\nlibrary\n-------\n");
        for (key, value) in &self.library_counts {
            text.push_str(&format!("{key}: {value}\n"));
        }

        if !self.notes.is_empty() {
            text.push_str("\nnotes\n-----\n");
            for note in &self.notes {
                text.push_str(&format!("- {note}\n"));
            }
        }

        text
    }
}

/// Assemble the diagnostic report of the application.
///
/// The backends are described by the caller, because only the shell knows
/// which engine is connected.
pub fn diagnostic_report(
    settings: &Settings,
    diagnostics: &Diagnostics,
    audio_backend: &str,
    inference_backend: &str,
) -> DiagnosticReport {
    let mut report = DiagnosticReport {
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: format!("{} / {}", std::env::consts::OS, std::env::consts::ARCH),
        audio_backend: audio_backend.to_string(),
        inference_backend: inference_backend.to_string(),
        settings: Vec::new(),
        paths: Vec::new(),
        library_counts: Vec::new(),
        notes: Vec::new(),
    };

    report
        .settings
        .push(("schema version".into(), settings.schema_version.to_string()));
    report.settings.push((
        "audio sample rate".into(),
        settings.audio.sample_rate.to_string(),
    ));
    report.settings.push((
        "audio buffer size".into(),
        settings.audio.buffer_size.to_string(),
    ));
    report.settings.push((
        "audio output device".into(),
        display_device(&settings.audio.output_device),
    ));
    report.settings.push((
        "audio cue device".into(),
        display_device(&settings.audio.cue_device),
    ));
    report.settings.push((
        "pitch range".into(),
        format!("{} %", settings.audio.pitch_range_pct),
    ));
    let music_root = settings
        .resolved_music_root()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|error| format!("unresolved ({error})"));
    report.settings.push(("music root".into(), music_root));
    report
        .settings
        .push(("stem model".into(), settings.stems.model.clone()));
    report
        .settings
        .push(("stem count".into(), settings.stems.stem_count.to_string()));
    report.settings.push((
        "online lyrics lookup".into(),
        settings.lyrics.online_lookup.to_string(),
    ));
    report.settings.push((
        "update check".into(),
        settings.network.update_check.to_string(),
    ));

    report.paths.push((
        "settings file".into(),
        diagnostics.settings_path.to_string_lossy().into_owned(),
    ));
    report.paths.push((
        "library database".into(),
        diagnostics
            .library_database_path
            .to_string_lossy()
            .into_owned(),
    ));
    report.paths.push((
        "cache root".into(),
        diagnostics.cache_root.to_string_lossy().into_owned(),
    ));
    for directory in &diagnostics.directories {
        report.paths.push((
            format!("{} directory", directory.purpose.label()),
            format!(
                "{} (exists: {}, permissions: {})",
                directory.path.to_string_lossy(),
                directory.exists,
                directory.permissions
            ),
        ));
    }

    report
}

/// The text of an empty device name.
fn display_device(name: &str) -> String {
    if name.trim().is_empty() {
        "system default".to_string()
    } else {
        name.to_string()
    }
}
