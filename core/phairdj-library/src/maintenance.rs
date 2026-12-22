// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! maintenance.rs — Backup and integrity checks.
//!
//! A backup is a consistent snapshot of the library, produced with the
//! SQLite `VACUUM INTO` command.  Copying the file of a running database
//! would produce a torn copy — the write-ahead log may not be applied yet
//! — so the database itself writes the snapshot.
//!
//! The integrity check runs `PRAGMA integrity_check`.  A second check
//! reports the files that are referenced by the library but no longer
//! exist on disk; those rows are flagged, never deleted.

use std::path::{Path, PathBuf};

use phairdj_core::Result;

use crate::connect::Library;
use crate::schema::now_unix_ms;

/// Result of an integrity check of the database file.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct IntegrityReport {
    /// Whether the database file is structurally sound.
    pub ok: bool,
    /// When the check ran, in unix milliseconds.
    pub checked_at_unix_ms: i64,
    /// One entry per problem found; empty when the database is sound.
    pub issues: Vec<String>,
}

/// Result of the file existence check.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FileIntegrityReport {
    /// Number of tracks that were checked.
    pub checked: usize,
    /// Paths that are referenced but do not exist any more.
    pub missing: Vec<String>,
}

impl Library {
    /// Write a consistent snapshot of the library to `destination`.
    ///
    /// The snapshot is created by SQLite itself (`VACUUM INTO`), so it is
    /// complete even while the library is in use.  An existing file at
    /// `destination` is replaced.  The path of the snapshot is returned.
    pub fn backup(&self, destination: &Path) -> Result<PathBuf> {
        if let Some(parent) = destination.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        if destination.exists() {
            std::fs::remove_file(destination)?;
        }

        let escaped = destination.to_string_lossy().replace('\'', "''");
        self.conn
            .execute_batch(&format!("VACUUM INTO '{escaped}'"))
            .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;
        Ok(destination.to_path_buf())
    }

    /// Check the database file for corruption.
    ///
    /// The result is reported verbatim: `ok` is true when
    /// `PRAGMA integrity_check` found nothing to complain about.
    pub fn integrity_check(&self) -> Result<IntegrityReport> {
        let mut statement = self
            .conn
            .prepare("PRAGMA integrity_check")
            .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;

        let mut issues = Vec::new();
        for row in rows {
            let message = row.map_err(|e| phairdj_core::Error::Database(e.to_string()))?;
            if message != "ok" {
                issues.push(message);
            }
        }

        Ok(IntegrityReport {
            ok: issues.is_empty(),
            checked_at_unix_ms: now_unix_ms(),
            issues,
        })
    }

    /// Report the tracks whose file no longer exists.
    ///
    /// The rows are only reported, never deleted.
    pub fn missing_files(&self) -> Result<FileIntegrityReport> {
        let mut statement = self
            .conn
            .prepare("SELECT path FROM tracks ORDER BY path")
            .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;

        let mut checked = 0usize;
        let mut missing = Vec::new();
        for row in rows {
            let path = row.map_err(|e| phairdj_core::Error::Database(e.to_string()))?;
            checked += 1;
            if !Path::new(&path).exists() {
                missing.push(path);
            }
        }
        Ok(FileIntegrityReport { checked, missing })
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Track;

    fn library() -> (tempfile::TempDir, Library) {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path().join("library.db")).unwrap();
        lib.insert_track(&Track::new_from_path("/music/song.flac"))
            .unwrap();
        (dir, lib)
    }

    #[test]
    fn an_intact_database_passes_the_integrity_check() {
        let (_dir, lib) = library();
        let report = lib.integrity_check().unwrap();
        assert!(report.ok);
        assert!(report.issues.is_empty());
        assert!(report.checked_at_unix_ms > 0);
    }

    #[test]
    fn a_backup_is_a_readable_copy_of_the_library() {
        let (dir, lib) = library();
        let destination = dir.path().join("backup.db");
        let written = lib.backup(&destination).unwrap();
        assert_eq!(written, destination);
        assert!(destination.exists());

        let copy = Library::open(&destination).unwrap();
        assert_eq!(copy.count().unwrap(), lib.count().unwrap());
    }

    #[test]
    fn a_backup_replaces_an_existing_file() {
        let (dir, lib) = library();
        let destination = dir.path().join("backup.db");
        std::fs::write(&destination, b"stale").unwrap();
        lib.backup(&destination).unwrap();
        let copy = Library::open(&destination).unwrap();
        assert_eq!(copy.count().unwrap(), 1);
    }

    #[test]
    fn missing_files_are_reported_without_deleting_rows() {
        let (_dir, lib) = library();
        let report = lib.missing_files().unwrap();
        assert_eq!(report.checked, 1);
        assert_eq!(report.missing.len(), 1);
        assert_eq!(lib.count().unwrap(), 1);
    }
}
