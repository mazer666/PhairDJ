// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! import.rs — Folder scanning and single-file import.
//!
//! Import is idempotent.  A file is identified by the SHA-256 hash of its
//! *content*, so a second scan of the same folder neither creates a second
//! row nor touches the file on disk.  A file that was moved or renamed
//! keeps its hash and is re-associated with the existing row instead of
//! being duplicated.
//!
//! The scanner never copies, moves or rewrites an audio file.  It only
//! reads them.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use phairdj_core::{Result, TrackId};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use crate::connect::Library;
use crate::glob;
use crate::hash;
use crate::schema::Track;

/// File extensions PhairDJ understands at import time.
const AUDIO_EXTENSIONS: &[&str] = &[
    "wav", "wave", "flac", "aiff", "aif", "mp3", "m4a", "aac", "ogg", "opus",
];

// ---------------------------------------------------------------------------
// Options and report
// ---------------------------------------------------------------------------

/// Options that steer a folder scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanOptions {
    /// Descend into sub folders.
    pub recursive: bool,
    /// Follow symbolic links (a symlink loop is detected and stopped).
    pub follow_symlinks: bool,
    /// Glob patterns of files that must not be imported, e.g. `"*.tmp"`.
    pub ignore_globs: Vec<String>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            recursive: true,
            follow_symlinks: false,
            ignore_globs: Vec::new(),
        }
    }
}

/// Outcome of scanning a folder.
///
/// The counters describe the scan as a whole:
///
/// * `scanned_files` — every file the walker visited.
/// * `imported` — files that produced a new row.
/// * `skipped` — files that were not import candidates (unsupported
///   extension, ignore pattern, or a symlink that was not followed).
/// * `duplicates` — files whose content was already known; no new row.
/// * `failed` — files that could not be imported, with the reason.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    /// Files visited by the scanner.
    pub scanned_files: u32,
    /// Files that were added to the library.
    pub imported: u32,
    /// Files that were skipped.
    pub skipped: u32,
    /// Files whose content was already in the library.
    pub duplicates: u32,
    /// Files that could not be imported: path and reason.
    pub failed: Vec<(PathBuf, String)>,
}

impl ScanReport {
    /// Number of newly imported files (legacy name of `imported`).
    pub fn added(&self) -> u32 {
        self.imported
    }

    /// Number of duplicate files (legacy name of `duplicates`).
    pub fn duplicate(&self) -> u32 {
        self.duplicates
    }

    /// The failures as printable strings.
    pub fn errors(&self) -> Vec<String> {
        self.failed
            .iter()
            .map(|(path, reason)| format!("{}: {reason}", path.display()))
            .collect()
    }

    /// Whether at least one file could not be imported.
    pub fn has_failures(&self) -> bool {
        !self.failed.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Outcome of a single-file import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportOutcome {
    /// File was not in the library; a new row was inserted.
    Added(TrackId),
    /// File was already present; the existing id is returned.
    Existing(TrackId),
}

impl ImportOutcome {
    /// The id of the track, regardless of the outcome.
    pub fn id(&self) -> TrackId {
        match *self {
            ImportOutcome::Added(id) | ImportOutcome::Existing(id) => id,
        }
    }

    /// Whether a new row was created.
    pub fn is_new(&self) -> bool {
        matches!(self, ImportOutcome::Added(_))
    }
}

/// Import a single file.
///
/// Returns the new track id, or the existing one if the file — or its
/// content — was already known.
pub fn import_file(lib: &Library, path: impl AsRef<Path>) -> Result<ImportOutcome> {
    let path = path.as_ref();
    if !path.exists() {
        return Err(phairdj_core::Error::FileNotFound {
            path: path.display().to_string(),
        });
    }
    import_one(lib, path, None)
}

/// Scan `root` and import every supported audio file.
///
/// The scan is idempotent: running it twice over the same folder imports
/// the files once and reports them as duplicates the second time.
pub fn scan_folder(
    lib: &Library,
    root: impl AsRef<Path>,
    options: &ScanOptions,
) -> Result<ScanReport> {
    let root = root.as_ref();
    if !root.exists() {
        return Err(phairdj_core::Error::FileNotFound {
            path: root.display().to_string(),
        });
    }

    let mut report = ScanReport::default();
    let mut visited = HashSet::new();
    walk(lib, root, root, options, &mut report, &mut visited)?;
    debug!(?report, "scan complete");
    Ok(report)
}

/// Scan `root` with the default options (recursive, no symlinks).
pub fn scan_folder_with_defaults(lib: &Library, root: impl AsRef<Path>) -> Result<ScanReport> {
    scan_folder(lib, root, &ScanOptions::default())
}

impl Library {
    /// Scan `root` and import every supported audio file.
    pub fn scan_folder(&self, root: &Path, options: &ScanOptions) -> Result<ScanReport> {
        scan_folder(self, root, options)
    }
}

// ---------------------------------------------------------------------------
// Implementation
// ---------------------------------------------------------------------------

/// Import one file, using the content hash as the duplicate key.
fn import_one(lib: &Library, path: &Path, root: Option<&Path>) -> Result<ImportOutcome> {
    let metadata = std::fs::metadata(path)?;
    let content_hash = hash::sha256_file(path)?;
    let size = metadata.len();
    let mtime_ms = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|delta| delta.as_millis() as i64);
    let path_str = path.to_string_lossy().to_string();
    let rel_path = root
        .and_then(|root| path.strip_prefix(root).ok())
        .map(|relative| relative.to_string_lossy().to_string());

    // A row that already stores this path.
    let by_path: Option<(String, Option<String>)> = lib
        .conn()
        .query_row(
            "SELECT id, content_hash FROM tracks WHERE path = ?",
            [&path_str],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;

    // A row that already stores this content under a different path.
    let by_hash: Option<(String, String)> = lib
        .conn()
        .query_row(
            "SELECT id, path FROM tracks WHERE content_hash = ? AND path <> ? LIMIT 1",
            rusqlite::params![content_hash, path_str],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;

    if let Some((id_s, _stored_hash)) = by_path {
        let id = parse_id(&id_s)?;
        // The path is known.  The file facts are refreshed; the content
        // hash changes only when the file itself was edited.
        lib.conn()
            .execute(
                "UPDATE tracks
                    SET content_hash = ?, file_size_bytes = ?, file_mtime_ms = ?
                  WHERE id = ?",
                rusqlite::params![content_hash, size as i64, mtime_ms, id_s],
            )
            .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;
        return Ok(ImportOutcome::Existing(id));
    }

    if let Some((id_s, _old_path)) = by_hash {
        // The same content under a different path: the file was moved.
        // The row is re-associated instead of being duplicated.
        let id = parse_id(&id_s)?;
        lib.conn()
            .execute(
                "UPDATE tracks
                    SET path = ?, rel_path = ?, file_size_bytes = ?, file_mtime_ms = ?
                  WHERE id = ?",
                rusqlite::params![path_str, rel_path, size as i64, mtime_ms, id_s],
            )
            .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;
        return Ok(ImportOutcome::Existing(id));
    }

    let (title, artist) = derive_metadata(path, root);
    let mut track = Track::new_from_path(path_str);
    track.rel_path = rel_path;
    track.title = title;
    track.artist = artist;
    track.content_hash = Some(content_hash);
    track.file_size_bytes = Some(size);
    track.file_mtime_ms = mtime_ms;
    let id = lib.insert_track(&track)?;
    Ok(ImportOutcome::Added(id))
}

/// Walk a directory and import what it finds.
fn walk(
    lib: &Library,
    dir: &Path,
    root: &Path,
    options: &ScanOptions,
    report: &mut ScanReport,
    visited: &mut HashSet<PathBuf>,
) -> Result<()> {
    if options.follow_symlinks {
        // Guard against symlink loops: every directory is visited once.
        if let Ok(canonical) = std::fs::canonicalize(dir) {
            if !visited.insert(canonical) {
                return Ok(());
            }
        }
    }

    let entries = std::fs::read_dir(dir)?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;

        if file_type.is_symlink() {
            if !options.follow_symlinks {
                report.skipped += 1;
                continue;
            }
            // Follow the link and treat the target like a normal entry.
            let target = match std::fs::metadata(&path) {
                Ok(target) => target,
                Err(error) => {
                    // A broken link is reported, it does not abort the scan.
                    report.failed.push((path.clone(), error.to_string()));
                    continue;
                }
            };
            if target.is_dir() {
                if options.recursive {
                    walk(lib, &path, root, options, report, visited)?;
                }
            } else if target.is_file() {
                visit_file(lib, &path, root, options, report);
            }
            continue;
        }

        if file_type.is_dir() {
            if options.recursive {
                walk(lib, &path, root, options, report, visited)?;
            }
        } else if file_type.is_file() {
            visit_file(lib, &path, root, options, report);
        }
    }
    Ok(())
}

/// Consider one file for the import.
fn visit_file(
    lib: &Library,
    path: &Path,
    root: &Path,
    options: &ScanOptions,
    report: &mut ScanReport,
) {
    report.scanned_files += 1;

    let relative = path.strip_prefix(root).unwrap_or(path);
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    if glob::matches_any(&options.ignore_globs, relative, &file_name) {
        report.skipped += 1;
        return;
    }
    if !is_audio(path) {
        report.skipped += 1;
        return;
    }

    match import_one(lib, path, Some(root)) {
        Ok(ImportOutcome::Added(_)) => report.imported += 1,
        Ok(ImportOutcome::Existing(_)) => report.duplicates += 1,
        Err(error) => {
            warn!(?path, %error, "import failed");
            report.failed.push((path.to_path_buf(), error.to_string()));
        }
    }
}

/// Title and artist derived from the file name and its folder.
///
/// Tag reading is a later milestone; until then the library falls back to
/// the file name as title and to the folder name as artist, which is the
/// usual DJ collection layout.  A file that lies directly in the scan
/// root gets no artist — the root folder is the collection, not an
/// artist.
fn derive_metadata(path: &Path, root: Option<&Path>) -> (Option<String>, Option<String>) {
    let title = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .filter(|stem| !stem.is_empty());

    let artist = path
        .parent()
        .and_then(|parent| parent.file_name())
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .filter(|_| match (path.parent(), root) {
            (Some(parent), Some(root)) => parent != root,
            _ => true,
        });

    (title, artist)
}

/// Whether the file has an extension the library understands.
fn is_audio(path: &Path) -> bool {
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        let lowered = extension.to_ascii_lowercase();
        return AUDIO_EXTENSIONS.iter().any(|known| *known == lowered);
    }
    false
}

/// Parse a stored id.
fn parse_id(value: &str) -> Result<TrackId> {
    TrackId::parse(value).map_err(|error| phairdj_core::Error::Database(error.to_string()))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    fn temp_lib_with_files() -> (tempfile::TempDir, PathBuf, Library) {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("music");
        std::fs::create_dir_all(music.join("artist")).unwrap();
        // Every file gets its own content: the library identifies
        // duplicates by the hash of the content, not by the name.
        for (name, content) in [
            ("a.flac", b"first".as_slice()),
            ("b.mp3", b"second".as_slice()),
            ("artist/c.wav", b"third".as_slice()),
        ] {
            let path = music.join(name);
            File::create(&path).unwrap().write_all(content).unwrap();
        }
        File::create(music.join("readme.txt"))
            .unwrap()
            .write_all(b"")
            .unwrap();
        let lib = Library::open(dir.path().join("library.db")).unwrap();
        (dir, music, lib)
    }

    #[test]
    fn scan_finds_only_audio_files() {
        let (_dir, music, lib) = temp_lib_with_files();
        let report = scan_folder(&lib, &music, &ScanOptions::default()).unwrap();
        assert_eq!(report.imported, 3);
        assert_eq!(report.skipped, 1);
        assert_eq!(report.duplicates, 0);
        assert_eq!(report.scanned_files, 4);
    }

    #[test]
    fn a_second_scan_reports_duplicates_and_imports_nothing() {
        let (_dir, music, lib) = temp_lib_with_files();
        let _ = scan_folder(&lib, &music, &ScanOptions::default()).unwrap();
        let second = scan_folder(&lib, &music, &ScanOptions::default()).unwrap();
        assert_eq!(second.imported, 0);
        assert_eq!(second.duplicates, 3);
        assert_eq!(lib.count().unwrap(), 3);
    }

    #[test]
    fn import_file_idempotent() {
        let (_dir, music, lib) = temp_lib_with_files();
        let first = import_file(&lib, music.join("a.flac")).unwrap();
        let second = import_file(&lib, music.join("a.flac")).unwrap();
        assert!(matches!(first, ImportOutcome::Added(_)));
        assert!(matches!(second, ImportOutcome::Existing(_)));
        assert_eq!(first.id(), second.id());
    }

    #[test]
    fn import_file_rejects_a_missing_file() {
        let (_dir, music, lib) = temp_lib_with_files();
        let error = import_file(&lib, music.join("missing.flac")).expect_err("must fail");
        assert!(
            matches!(error, phairdj_core::Error::FileNotFound { .. }),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn scan_folder_rejects_a_missing_root() {
        let (_dir, music, lib) = temp_lib_with_files();
        let error = scan_folder(&lib, music.join("missing"), &ScanOptions::default())
            .expect_err("must fail");
        assert!(
            matches!(error, phairdj_core::Error::FileNotFound { .. }),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn an_imported_file_is_stored_with_its_path() {
        let (_dir, music, lib) = temp_lib_with_files();
        let file = music.join("a.flac");
        let outcome = import_file(&lib, &file).unwrap();
        let track = lib.get_track(outcome.id()).unwrap();
        assert_eq!(track.path, file.to_string_lossy());
        assert_eq!(lib.count().unwrap(), 1);
    }

    #[test]
    fn a_scan_of_readable_files_reports_no_errors() {
        let (_dir, music, lib) = temp_lib_with_files();
        let report = scan_folder(&lib, &music, &ScanOptions::default()).unwrap();
        assert_eq!(report.imported, 3);
        assert!(report.errors().is_empty());
        assert!(!report.has_failures());
    }
}
