// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! io.rs — the reads and writes of the shell.
//!
//! Every function here talks to the real library or to the real settings
//! file. The shell never fabricates a result.

use std::path::Path;

use phairdj_core::config::Settings;
use phairdj_library::{Library, Query, ScanOptions, ScanReport};

use super::{AppState, LoadedTracks, TRACK_LIST_LIMIT};

// ---------------------------------------------------------------------------
// Reading and writing
// ---------------------------------------------------------------------------

/// Read the track list from the library database.
pub fn load_tracks(library_path: &Path) -> Result<LoadedTracks, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    let count = library.count().map_err(|error| error.to_string())?;
    let tracks = library
        .search(&Query {
            limit: Some(TRACK_LIST_LIMIT),
            ..Query::default()
        })
        .map_err(|error| error.to_string())?;
    Ok(LoadedTracks { tracks, count })
}

/// Scan the music folder and import every supported audio file.
pub fn scan_music_folder(
    library_path: &Path,
    root: &Path,
    options: &ScanOptions,
) -> Result<ScanReport, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .scan_folder(root, options)
        .map_err(|error| error.to_string())
}

/// Write the settings to the user settings file.
///
/// The file is the one `Settings::save` would use, so the shell writes
/// exactly the file the loader reads.
pub fn save_settings(settings: &Settings, path: &Path) -> Result<(), String> {
    settings.save_to(path).map_err(|error| error.to_string())
}

/// The message that tells the user what the save of the settings did.
///
/// The audio stream is opened at the start of the application: a new
/// sample rate or a new buffer size is only used after a restart, and
/// the user has to know that.
pub fn settings_saved_notice(state: &AppState) -> String {
    let path = state.settings_path.display().to_string();

    if state.dj.sample_rate() != state.settings.audio.sample_rate
        || state.dj.buffer_size() != state.settings.audio.buffer_size
    {
        return format!(
            "The settings were saved to {path}. Restart PhairDJ to use the new audio settings ({} Hz, {} frames).",
            state.settings.audio.sample_rate, state.settings.audio.buffer_size
        );
    }

    format!("The settings were saved to {path}.")
}
