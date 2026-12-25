// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/paths.rs — the paths of the files of the user.
//!
//! Every path of the application is resolved here, so that the place of
//! the data of the user is decided in one place.  The paths follow the
//! platform: the settings live in the configuration directory of the
//! platform, the library and the recordings in the data directory of the
//! platform or next to the music of the user.

use std::path::{Path, PathBuf};

use directories::UserDirs;

use super::diagnostics;
use crate::{Error, Result};

/// The name of the file the settings of the user live in.
///
/// The name lives here, so that the loader, the diagnostics and the
/// shell always talk about the same file.
pub const SETTINGS_FILE_NAME: &str = "settings.toml";

/// Return the path to the user settings file, creating the parent
/// directory if needed.
pub fn user_settings_path() -> Result<PathBuf> {
    let directory = user_config_directory()?;
    diagnostics::ensure_private_dir(&directory)?;
    Ok(directory.join(SETTINGS_FILE_NAME))
}

/// The directory that holds the settings of the user.
///
/// The directory is resolved but not created: a caller that only needs
/// the path writes nothing into the directory of the host.
pub fn user_config_directory() -> Result<PathBuf> {
    Ok(diagnostics::project_dirs()?
        .config_local_dir()
        .to_path_buf())
}

/// The path of the user settings file, without touching the disk.
///
/// The loader resolves the path of the settings file before it reads
/// it.  A caller that only needs the path — a test that must not read
/// the configuration of the machine it runs on, for example — uses
/// this function instead of `user_settings_path`, which creates the
/// directory of the user.
pub fn resolve_user_settings_path() -> Result<PathBuf> {
    Ok(user_config_directory()?.join(SETTINGS_FILE_NAME))
}

/// Return the path to a file of the user configuration directory.
///
/// The file lives next to the user settings; the directory is created
/// with the permissions SEC-004 asks for when it does not exist yet.
/// The name is the plain file name, without a directory: a name with a
/// path in it is refused, so that a caller cannot write outside the
/// configuration of the user.
pub fn user_config_file_path(name: &str) -> Result<PathBuf> {
    if name.is_empty() || name.contains('/') || name.contains('\\') {
        return Err(Error::Settings(format!(
            "{name} is not a plain file name of the user configuration directory"
        )));
    }

    let directory = user_config_directory()?;
    diagnostics::ensure_private_dir(&directory)?;
    Ok(directory.join(name))
}

/// Return the path to the local library database.
///
/// The database lives next to the user settings in the platform-local
/// application data directory. It is the single source of truth for the
/// imported tracks.
pub fn library_database_path() -> Result<PathBuf> {
    let dirs = diagnostics::project_dirs()?;
    let directory = dirs.data_local_dir().to_path_buf();
    diagnostics::ensure_private_dir(&directory)?;
    Ok(directory.join("library.db"))
}

/// Return the folder the master mix recordings of the user live in.
///
/// The recordings are files of the user: they belong next to the music
/// of the user, so that a set of the user is found again after the
/// session is over.  A machine without a music folder keeps them in the
/// application data directory, so that a recording is never lost.
///
/// The folder is not created here: it appears when the first recording
/// is started, so that an installation that never records does not
/// leave a folder behind.
pub fn user_recordings_dir() -> Result<PathBuf> {
    if let Some(music) = UserDirs::new().and_then(|dirs| dirs.audio_dir().map(Path::to_path_buf)) {
        return Ok(music.join("PhairDJ").join("Recordings"));
    }

    let dirs = diagnostics::project_dirs()?;
    Ok(dirs.data_local_dir().to_path_buf().join("Recordings"))
}

/// Expand a leading tilde into the home directory of the user.
pub fn expand_home(path: &str) -> Result<PathBuf> {
    let trimmed = path.trim();
    if trimmed == "~" {
        return home_directory();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return Ok(home_directory()?.join(rest));
    }
    Ok(PathBuf::from(trimmed))
}

/// The home directory of the user running the application.
fn home_directory() -> Result<PathBuf> {
    UserDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .ok_or_else(|| Error::Settings("cannot determine the home directory".into()))
}
