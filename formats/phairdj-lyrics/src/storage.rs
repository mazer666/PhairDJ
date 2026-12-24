// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! File access for user data (SEC-004).
//!
//! Every file the lyrics resolver reads or writes holds user data.  Two
//! rules apply to all of them:
//!
//! * a symbolic link in the place of a data file is refused — writing
//!   through it would change a file the application does not own,
//! * a file is written to a temporary file in the same directory and then
//!   renamed into place, so that a reader never sees a half-written file,
//!   and it is created with mode 0600, so that it is never readable by
//!   another account of the machine.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use phairdj_core::Error as CoreError;

use crate::{LyricsError, Result};

/// Counts the temporary files, so that two writes in the same process do
/// not fight for the same name.
static TEMPORARY_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// The mode a user data file is created with (SEC-004 criterion 2).
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// Refuse a path that is a symbolic link.
///
/// The rule itself lives in the core, so that the settings file, the
/// database, the macros and the lyrics share one implementation (SEC-004
/// criterion 3).
pub fn refuse_symbolic_link(path: &Path) -> Result<()> {
    phairdj_core::config::diagnostics::refuse_symbolic_link(path).map_err(|_| {
        LyricsError::SymlinkRefused {
            path: path.display().to_string(),
        }
    })
}

/// Read a text file that holds user data.
///
/// A missing file is reported as `None`; the caller decides whether the
/// absence is an error.  A symbolic link is refused.
pub fn read_text(path: &Path) -> Result<Option<String>> {
    refuse_symbolic_link(path)?;
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(LyricsError::Io {
            path: path.display().to_string(),
            source,
        }),
    }
}

/// Write a text file that holds user data.
///
/// The document is written to a temporary file in the same directory and
/// renamed into place.  The temporary file is created with mode 0600 and is
/// never wider, so the content is not readable by another account while it
/// is written (SEC-004 criterion 2).
pub fn write_private_atomic(path: &Path, contents: &str) -> Result<()> {
    refuse_symbolic_link(path)?;

    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let temporary = temporary_path(parent, path);

    let result = write_new_private_file(&temporary, contents).and_then(|()| {
        // The destination is checked again: between the first check and the
        // rename, the path could have been replaced by a symbolic link.
        refuse_symbolic_link(path)?;
        std::fs::rename(&temporary, path).map_err(|source| LyricsError::Io {
            path: path.display().to_string(),
            source,
        })
    });

    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

/// The name of the temporary file that holds the document while it is
/// written.
fn temporary_path(parent: &Path, path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "lyrics".to_string());
    let counter = TEMPORARY_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".{file_name}.{}.{counter}.tmp", std::process::id()))
}

/// Create a file with the permissions of user data and write into it.
///
/// The file is created with mode 0600 in the first place — it is never
/// widened and narrowed again, so it is never readable by another account
/// in between.
fn write_new_private_file(path: &Path, contents: &str) -> Result<()> {
    use std::io::Write;

    refuse_symbolic_link(path)?;

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(FILE_MODE);
    }

    let mut file = options.open(path).map_err(|source| LyricsError::Io {
        path: path.display().to_string(),
        source,
    })?;
    file.write_all(contents.as_bytes())
        .and_then(|()| file.flush())
        .map_err(|source| LyricsError::Io {
            path: path.display().to_string(),
            source,
        })?;
    drop(file);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(FILE_MODE)).map_err(
            |source| LyricsError::Io {
                path: path.display().to_string(),
                source,
            },
        )?;
    }

    Ok(())
}

/// Create a directory that holds user data and make it private.
///
/// The directory is created with mode 0700 and an existing directory is
/// narrowed to the same mode.  A symbolic link in the place of the
/// directory is refused.
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    phairdj_core::config::diagnostics::ensure_private_dir(path)
        .map_err(|error| map_core_error(error, path))
}

/// Translate an error of the core into an error of this crate.
pub fn map_core_error(error: CoreError, path: &Path) -> LyricsError {
    match error {
        CoreError::Io(source) => LyricsError::Io {
            path: path.display().to_string(),
            source,
        },
        other => LyricsError::Core(other.to_string()),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_file_keeps_its_content() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("lyrics.lrc");
        write_private_atomic(&path, "[00:01.00]Text\n").expect("write");
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            "[00:01.00]Text\n"
        );
    }

    #[test]
    fn a_written_file_is_private_to_the_owner() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("lyrics.lrc");
        write_private_atomic(&path, "Text").expect("write");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "the file must not be world readable");
        }
    }

    #[test]
    fn a_written_file_replaces_the_previous_one_without_a_leftover() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("lyrics.lrc");
        write_private_atomic(&path, "first").expect("write");
        write_private_atomic(&path, "second").expect("write");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "second");

        let leftovers: Vec<_> = std::fs::read_dir(directory.path())
            .expect("read the directory")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "no temporary file may be left behind");
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_refused_on_write() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let target = directory.path().join("target.txt");
        let link = directory.path().join("link.txt");
        std::fs::write(&target, "original").expect("write the target");
        symlink(&target, &link);

        let error = write_private_atomic(&link, "changed").expect_err("must refuse");
        assert!(matches!(error, LyricsError::SymlinkRefused { .. }));
        assert_eq!(std::fs::read_to_string(&target).expect("read"), "original");
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_refused_on_read() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let target = directory.path().join("target.txt");
        let link = directory.path().join("link.txt");
        std::fs::write(&target, "original").expect("write the target");
        symlink(&target, &link);

        let error = read_text(&link).expect_err("must refuse");
        assert!(matches!(error, LyricsError::SymlinkRefused { .. }));
    }

    #[test]
    fn a_missing_file_is_reported_as_absent() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = directory.path().join("missing.lrc");
        assert_eq!(read_text(&path).expect("read"), None);
    }

    /// Create a symbolic link.  The tests that use it run on the platforms
    /// that support them.
    #[cfg(unix)]
    fn symlink(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).expect("create the symbolic link");
    }
}
