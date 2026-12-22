// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app.rs — the state of the desktop shell and the logic behind it.
//!
//! The module holds three things:
//!
//!   * the state of the window ([AppState]),
//!   * the messages the panels send ([Message]) and the update function
//!     that answers them,
//!   * the start-up logic ([bootstrap]) that builds the state without a
//!     window, so it can be tested.
//!
//! Rules that hold here:
//!   - a broken user file, a missing database or a missing folder is
//!     reported, never fatal: the application starts in any case;
//!   - every number the user sees comes from the real library, never from
//!     a placeholder.

use std::path::{Path, PathBuf};

use iced::Task;
use phairdj_core::config::{self, Diagnostics, DirectoryPurpose, ResolvedDirectory, Settings};
use phairdj_library::{Library, Query, ScanOptions, ScanReport, Track};

use crate::model::{self, SortKey};

mod io;
mod paths;
mod report;

pub use io::{load_tracks, save_settings, scan_music_folder};
pub use paths::locate_config_file;
pub use report::{diagnostic_report, write_diagnostic_dump};

/// How many tracks the shell loads into the list.
///
/// The library search has its own default limit; the shell asks for more
/// so that a big collection is not silently cut off.
const TRACK_LIST_LIMIT: u32 = 1000;

// ---------------------------------------------------------------------------
// Panels
// ---------------------------------------------------------------------------

/// The panel the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// The track list, the search field and the import action.
    Library,
    /// The resolved paths and the music root editor.
    Settings,
    /// The resolved paths, their state and the application version.
    Diagnostics,
}

impl Panel {
    /// The label of the panel button.
    pub fn label(self) -> &'static str {
        match self {
            Panel::Library => "Library",
            Panel::Settings => "Settings",
            Panel::Diagnostics => "Diagnostics",
        }
    }
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

/// Everything the panels can tell the application.
#[derive(Debug, Clone)]
pub enum Message {
    /// Show another panel.
    SelectPanel(Panel),
    /// The search field changed.
    FilterChanged(String),
    /// The list is sorted by another column.
    SortBy(SortKey),
    /// Reload the track list from the database.
    ReloadLibrary,
    /// The track list was read.
    TracksLoaded(Result<LoadedTracks, String>),
    /// Scan the music folder.
    ScanMusicFolder,
    /// The scan finished.
    ScanFinished(Result<ScanReport, String>),
    /// The music root field changed.
    MusicRootChanged(String),
    /// Write the settings to the user settings file.
    SaveSettings,
    /// The settings were written.
    ///
    /// The settings are boxed: they are much bigger than the other
    /// variants of the message.
    SettingsSaved(Result<Box<Settings>, String>),
    /// Write the diagnostic dump to a file.
    ExportDiagnosticDump,
    /// The diagnostic dump was written.
    DiagnosticDumpExported(Result<PathBuf, String>),
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// The tracks read from the database together with the real row count.
#[derive(Debug, Clone)]
pub struct LoadedTracks {
    /// The tracks of the library.
    pub tracks: Vec<Track>,
    /// The number of rows in the tracks table.
    pub count: i64,
}

/// The state of the application window.
#[derive(Debug)]
pub struct AppState {
    /// The merged settings of the two configuration layers.
    pub settings: Settings,
    /// The file the settings are written to.
    pub settings_path: PathBuf,
    /// The shipped defaults file, when it was found.
    pub defaults_path: Option<PathBuf>,
    /// The schema file, when it was found.
    pub schema_path: Option<PathBuf>,
    /// Whether the settings matched the schema.
    pub schema_validated: bool,
    /// The resolved paths of the application.
    pub diagnostics: Diagnostics,
    /// The library database.
    pub library_path: PathBuf,
    /// Whether the database existed before the application started.
    pub database_present: bool,
    /// The music root the scanner reads.
    pub music_root: PathBuf,
    /// The music root as it is shown in the settings editor.
    pub music_root_input: String,
    /// Whether the music root exists.
    pub music_root_present: bool,
    /// The root of the stem and analysis cache.
    pub cache_root: PathBuf,
    /// The tracks of the library.
    pub tracks: Vec<Track>,
    /// The tracks after filtering and sorting.
    pub visible_tracks: Vec<Track>,
    /// The text of the search field.
    pub filter_text: String,
    /// The column the list is sorted by.
    pub sort_key: SortKey,
    /// The number of rows in the tracks table.
    pub track_count: i64,
    /// When the last scan finished, in unix milliseconds.
    pub last_scan_at_ms: Option<i64>,
    /// The summary of the last scan.
    pub last_scan_summary: Option<String>,
    /// The failures of the last scan.
    pub last_scan_failures: Vec<String>,
    /// The last error the application ran into.
    pub last_error: Option<String>,
    /// The messages that warn about a broken configuration.
    pub warnings: Vec<String>,
    /// The result of the last settings write.
    pub settings_notice: Option<String>,
    /// The panel the window shows.
    pub panel: Panel,
    /// Whether a scan is running.
    pub busy: bool,
    /// The file the last diagnostic dump was written to.
    pub dump_path: Option<PathBuf>,
}

impl AppState {
    /// Apply the search text and recompute the visible tracks.
    pub fn set_filter(&mut self, text: String) {
        self.filter_text = text;
        self.recompute_visible();
    }

    /// Change the sort column and recompute the visible tracks.
    pub fn set_sort(&mut self, key: SortKey) {
        self.sort_key = key;
        self.recompute_visible();
    }

    /// Filter and sort the loaded tracks.
    pub fn recompute_visible(&mut self) {
        let mut visible = model::filter_tracks(&self.tracks, &self.filter_text);
        model::sort_tracks(&mut visible, self.sort_key);
        self.visible_tracks = visible;
    }

    /// The options the folder scan runs with.
    pub fn scan_options(&self) -> ScanOptions {
        ScanOptions {
            recursive: true,
            follow_symlinks: self.settings.library.follow_symlinks,
            ignore_globs: self.settings.library.ignore_files.clone(),
        }
    }

    /// The music root the scanner uses, resolved again after a change.
    pub fn resolve_music_root(&mut self) {
        self.music_root = self
            .settings
            .resolved_music_root()
            .unwrap_or_else(|_| PathBuf::from(self.settings.library.music_root.trim()));
        self.music_root_present = self.music_root.exists();
    }
}

// ---------------------------------------------------------------------------
// Start-up
// ---------------------------------------------------------------------------

/// The paths the start-up needs.
///
/// The production start-up resolves them from the platform conventions
/// (see [bootstrap]); the tests build them from a temporary directory, so
/// no test ever touches a real user path.
#[derive(Debug, Clone)]
pub struct BootstrapPaths {
    /// The user settings file.
    pub settings_file: PathBuf,
    /// The shipped defaults file, when it exists.
    pub defaults_file: Option<PathBuf>,
    /// The schema file, when it exists.
    pub schema_file: Option<PathBuf>,
    /// The library database.
    pub library_db: PathBuf,
    /// The cache root, used when the settings do not name one.
    pub cache_root: PathBuf,
}

/// Start the application.
///
/// The settings are read, the library is opened and the tracks are
/// loaded.  A broken settings file, a missing database or a missing
/// music folder is reported as a warning: the application starts in any
/// case.
///
/// The error type is the one of `phairdj-core`; the only error it can
/// report is that the application directories cannot be determined.
pub fn bootstrap() -> phairdj_core::Result<AppState> {
    let diagnostics = config::diagnostics()?;
    let settings_path = config::user_settings_path()?;

    let paths = BootstrapPaths {
        settings_file: settings_path,
        defaults_file: locate_config_file("defaults.toml"),
        schema_file: locate_config_file("schema.json"),
        library_db: diagnostics.library_database_path.clone(),
        cache_root: diagnostics.cache_root.clone(),
    };

    Ok(bootstrap_with(&paths))
}

/// Start the application with explicit paths.
///
/// This is the function the tests use; it never touches a real user
/// directory.
pub fn bootstrap_with(paths: &BootstrapPaths) -> AppState {
    let mut warnings: Vec<String> = Vec::new();

    // --- settings -------------------------------------------------------
    let settings =
        match Settings::load_with_user_file(paths.defaults_file.as_deref(), &paths.settings_file) {
            Ok(settings) => settings,
            Err(error) => {
                warnings.push(format!(
                    "The settings could not be loaded ({error}). The built-in defaults are used."
                ));
                Settings::default()
            }
        };

    // --- schema ---------------------------------------------------------
    let mut schema_validated = false;
    match paths.schema_file.as_ref() {
        Some(schema) if schema.exists() => match settings.validate_against_schema(schema) {
            Ok(()) => schema_validated = true,
            Err(error) => warnings.push(format!("The settings do not match the schema ({error}).")),
        },
        Some(schema) => warnings.push(format!(
            "The schema file {} was not found, the settings were not validated.",
            schema.display()
        )),
        None => {
            warnings.push("No schema file was found, the settings were not validated.".to_string())
        }
    }

    // --- library --------------------------------------------------------
    let database_present = paths.library_db.exists();
    let mut tracks: Vec<Track> = Vec::new();
    let mut track_count: i64 = 0;

    match Library::open(&paths.library_db) {
        Ok(library) => {
            match library.count() {
                Ok(count) => track_count = count,
                Err(error) => {
                    warnings.push(format!("The number of tracks could not be read ({error})."))
                }
            }
            match library.search(&Query {
                limit: Some(TRACK_LIST_LIMIT),
                ..Query::default()
            }) {
                Ok(found) => tracks = found,
                Err(error) => warnings.push(format!("The track list could not be read ({error}).")),
            }
        }
        Err(error) => warnings.push(format!(
            "The library database could not be opened ({error})."
        )),
    }

    // --- paths ----------------------------------------------------------
    let user_config_dir = paths
        .settings_file
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let user_data_dir = paths
        .library_db
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    let cache_root = match settings.library.cache_root.trim() {
        "" => paths.cache_root.clone(),
        configured => config::expand_home(configured).unwrap_or_else(|_| PathBuf::from(configured)),
    };

    let diagnostics = Diagnostics {
        settings_path: paths.settings_file.clone(),
        library_database_path: paths.library_db.clone(),
        cache_root: cache_root.clone(),
        user_config_dir: user_config_dir.clone(),
        user_data_dir: user_data_dir.clone(),
        directories: vec![
            ResolvedDirectory::new(DirectoryPurpose::Settings, &user_config_dir),
            ResolvedDirectory::new(DirectoryPurpose::Library, &user_data_dir),
            ResolvedDirectory::new(DirectoryPurpose::Cache, &cache_root),
        ],
    };

    let mut state = AppState {
        music_root: PathBuf::new(),
        music_root_input: settings.library.music_root.clone(),
        music_root_present: false,
        settings,
        settings_path: paths.settings_file.clone(),
        defaults_path: paths.defaults_file.clone(),
        schema_path: paths.schema_file.clone(),
        schema_validated,
        diagnostics,
        library_path: paths.library_db.clone(),
        database_present,
        cache_root,
        tracks: Vec::new(),
        visible_tracks: Vec::new(),
        filter_text: String::new(),
        sort_key: SortKey::Title,
        track_count,
        last_scan_at_ms: None,
        last_scan_summary: None,
        last_scan_failures: Vec::new(),
        last_error: None,
        warnings,
        settings_notice: None,
        panel: Panel::Library,
        busy: false,
        dump_path: None,
    };

    state.resolve_music_root();
    state.tracks = tracks;
    state.recompute_visible();

    if !state.music_root_present {
        state.warnings.push(format!(
            "The music folder {} does not exist yet.",
            state.music_root.display()
        ));
    }

    state
}

/// A state for the case where the platform directories are unknown.
///
/// The application still starts: the paths are relative to the working
/// directory and the problem is reported in the panels.
pub fn fallback_state(reason: &str) -> AppState {
    let paths = BootstrapPaths {
        settings_file: PathBuf::from("PhairDJ").join("settings.toml"),
        defaults_file: locate_config_file("defaults.toml"),
        schema_file: locate_config_file("schema.json"),
        library_db: PathBuf::from("PhairDJ").join("library.db"),
        cache_root: PathBuf::from("PhairDJ").join("cache"),
    };

    let mut state = bootstrap_with(&paths);
    state.warnings.push(format!(
        "The application directories could not be determined ({reason}). Relative paths are used."
    ));
    state
}

// ---------------------------------------------------------------------------
// Update
// ---------------------------------------------------------------------------

/// Answer a message.
pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::SelectPanel(panel) => {
            state.panel = panel;
            Task::none()
        }
        Message::FilterChanged(text) => {
            state.set_filter(text);
            Task::none()
        }
        Message::SortBy(key) => {
            state.set_sort(key);
            Task::none()
        }
        Message::ReloadLibrary => {
            let path = state.library_path.clone();
            Task::perform(async move { load_tracks(&path) }, Message::TracksLoaded)
        }
        Message::TracksLoaded(Ok(loaded)) => {
            state.tracks = loaded.tracks;
            state.track_count = loaded.count;
            state.recompute_visible();
            Task::none()
        }
        Message::TracksLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::ScanMusicFolder => {
            let root = state.music_root.clone();
            if !root.exists() {
                state.last_error = Some(format!(
                    "The music folder {} does not exist.",
                    root.display()
                ));
                return Task::none();
            }
            let options = state.scan_options();
            let path = state.library_path.clone();
            state.busy = true;
            Task::perform(
                async move { scan_music_folder(&path, &root, &options) },
                Message::ScanFinished,
            )
        }
        Message::ScanFinished(Ok(report)) => {
            state.busy = false;
            state.last_scan_at_ms = Some(model::now_unix_ms());
            state.last_scan_summary = Some(model::scan_summary(&report));
            state.last_scan_failures = model::scan_failure_lines(&report);
            state.last_error = if report.has_failures() {
                Some(format!(
                    "{} file(s) could not be imported.",
                    report.failed.len()
                ))
            } else {
                None
            };
            let path = state.library_path.clone();
            Task::perform(async move { load_tracks(&path) }, Message::TracksLoaded)
        }
        Message::ScanFinished(Err(error)) => {
            state.busy = false;
            state.last_error = Some(error);
            Task::none()
        }
        Message::MusicRootChanged(text) => {
            state.music_root_input = text;
            Task::none()
        }
        Message::SaveSettings => {
            let mut settings = state.settings.clone();
            settings.library.music_root = state.music_root_input.trim().to_string();
            let path = state.settings_path.clone();
            Task::perform(
                async move {
                    save_settings(&settings, &path)?;
                    Ok(Box::new(settings))
                },
                Message::SettingsSaved,
            )
        }
        Message::SettingsSaved(Ok(settings)) => {
            state.settings = *settings;
            state.resolve_music_root();
            state.settings_notice = Some(format!(
                "The settings were saved to {}.",
                state.settings_path.display()
            ));
            state.last_error = None;
            Task::none()
        }
        Message::SettingsSaved(Err(error)) => {
            state.settings_notice = Some(format!("The settings were not saved: {error}"));
            state.last_error = Some(error);
            Task::none()
        }
        Message::ExportDiagnosticDump => {
            let report = diagnostic_report(state);
            let target = state.cache_root.join("diagnostics");
            Task::perform(
                async move { write_diagnostic_dump(&report, &target) },
                Message::DiagnosticDumpExported,
            )
        }
        Message::DiagnosticDumpExported(Ok(path)) => {
            state.dump_path = Some(path.clone());
            state.settings_notice = Some(format!(
                "The diagnostic report was written to {}.",
                path.display()
            ));
            state.last_error = None;
            Task::none()
        }
        Message::DiagnosticDumpExported(Err(error)) => {
            state.dump_path = None;
            state.settings_notice = Some(format!("The diagnostic report was not written: {error}"));
            state.last_error = Some(error);
            Task::none()
        }
    }
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

/// The status line of the window.
///
/// Every part comes from the real state: the row count of the database,
/// the time of the last scan and the last error.
pub fn status_summary(state: &AppState) -> String {
    let mut parts = Vec::new();

    if state.track_count == 0 {
        parts.push(model::empty_library_notice().to_string());
    } else {
        parts.push(format!("{} tracks in the database", state.track_count));
    }

    parts.push(match state.last_scan_at_ms {
        Some(moment) => format!("last scan: {}", model::format_timestamp(moment)),
        None => "last scan: never".to_string(),
    });

    if let Some(error) = state.last_error.as_ref() {
        parts.push(format!("last error: {error}"));
    }

    parts.join("  |  ")
}

#[cfg(test)]
mod tests;
