// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Cache directory layout helpers for stem files.
///
/// # Layout on disk
///
/// ```text
/// <app-support>/PhairDJ/cache/stems/
///   └── <track_uuid>/
///         ├── vocals.flac
///         ├── drums.flac
///         ├── bass.flac
///         └── other.flac
/// ```
///
/// This module provides functions to derive those paths from a `TrackId`
/// and to check whether all four stem files are already present (i.e. the
/// analysis was completed in a previous session).
///
/// All path logic is centralised here so that a rename only requires
/// touching this one file.
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use phairdj_core::{types::TrackId, Error, Result};

// ---------------------------------------------------------------------------
// StemPaths
// ---------------------------------------------------------------------------

/// Absolute paths to the four cached stem files for one track.
///
/// These files use the FLAC container, 16-bit PCM, at the source sample
/// rate (usually 44 100 Hz).
#[derive(Debug, Clone)]
pub struct StemPaths {
    /// Vocals (lead + backing).
    pub vocals: PathBuf,
    /// Drums (kick, snare, hats, cymbals).
    pub drums: PathBuf,
    /// Bass (bass guitar, sub-bass).
    pub bass: PathBuf,
    /// Other (guitars, synths, strings, …).
    pub other: PathBuf,
}

impl StemPaths {
    /// Return `true` if all four FLAC files exist on disk.
    pub fn all_exist(&self) -> bool {
        self.vocals.exists() && self.drums.exists() && self.bass.exists() && self.other.exists()
    }
}

// ---------------------------------------------------------------------------
// Root cache directory
// ---------------------------------------------------------------------------

/// Absolute path to the stem cache root directory.
///
/// On macOS: `~/Library/Application Support/io.PhairDJ.PhairDJ/cache/stems`
///
/// The directory is created if it does not exist yet.
pub fn stem_cache_root() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("io", "PhairDJ", "PhairDJ")
        .ok_or_else(|| Error::Settings("cannot determine app-support directory".into()))?;

    // We put stems under <data-dir>/cache/stems/ so they can be wiped
    // without touching settings or the database.
    let root = dirs.data_local_dir().join("cache").join("stems");
    std::fs::create_dir_all(&root)?;
    Ok(root)
}

/// Absolute path to the HTDemucs ONNX model file.
///
/// On macOS: `~/Library/Application Support/io.PhairDJ.PhairDJ/models/htdemucs.onnx`
pub fn model_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("io", "PhairDJ", "PhairDJ")
        .ok_or_else(|| Error::Settings("cannot determine app-support directory".into()))?;
    Ok(dirs.data_local_dir().join("models").join("htdemucs.onnx"))
}

// ---------------------------------------------------------------------------
// Per-track directory
// ---------------------------------------------------------------------------

/// Absolute path to the per-track stem directory.
///
/// The directory is created if it does not exist.
pub fn track_stem_dir(root: &Path, track: TrackId) -> Result<PathBuf> {
    let dir = root.join(track.to_string());
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Build `StemPaths` for a track given the cache root directory.
///
/// Does **not** check whether the files exist — call `StemPaths::all_exist`
/// for that.
pub fn stem_paths_for(root: &Path, track: TrackId) -> StemPaths {
    let track_id_s = track.to_string();
    let track_dir = root.join(track_id_s);

    let stem_path = |name: &str| track_dir.join(format!("{name}.flac"));

    StemPaths {
        vocals: stem_path("vocals"),
        drums: stem_path("drums"),
        bass: stem_path("bass"),
        other: stem_path("other"),
    }
}

// ---------------------------------------------------------------------------
// LRU cache pruning helpers
// ---------------------------------------------------------------------------

/// Total size of all FLAC files under `root`, in bytes.
///
/// Used by the LRU pruner to decide whether the cache budget is exceeded.
pub fn cache_size_bytes(root: &Path) -> u64 {
    walkdir_size(root)
}

/// Recursively sum the sizes of all files under `dir`.
fn walkdir_size(dir: &Path) -> u64 {
    // We avoid pulling in `walkdir` for this simple case.
    let mut total: u64 = 0;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                total += walkdir_size(&path);
            } else if let Ok(meta) = std::fs::metadata(&path) {
                total += meta.len();
            }
        }
    }
    total
}

/// Remove the stem directory for a single track (all four FLAC files).
///
/// Called by the LRU pruner when the cache is full.
pub fn remove_track_stems(root: &Path, track: TrackId) -> Result<()> {
    let dir = root.join(track.to_string());
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

/// The names of the four stem files of a track.
///
/// The names are the ones [`stem_paths_for`] builds; a folder that holds
/// one of them is a folder of derived stems.
const STEM_FILE_NAMES: [&str; 4] = ["vocals.flac", "drums.flac", "bass.flac", "other.flac"];

/// Remove every derived stem folder under `root`.
///
/// The clear touches the stems of the studio and nothing else: the
/// tracks of the user, the library and the separation model stay where
/// they are.  Only the folders that hold stem files are removed, so a
/// file that another part of the application keeps in the cache folder
/// survives the clear.
///
/// A cache folder that does not exist is not an error: there is nothing
/// to remove.  The answer is the number of bytes that were freed.
pub fn clear_cache(root: &Path) -> Result<u64> {
    if !root.exists() {
        return Ok(0);
    }

    let mut freed = 0;

    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();

        if !path.is_dir() || !is_stem_directory(&path) {
            continue;
        }

        freed += cache_size_bytes(&path);
        std::fs::remove_dir_all(&path)?;
    }

    Ok(freed)
}

/// True when the folder holds the stem files of a track.
///
/// A folder without a stem file is not a folder of derived stems: it is
/// left alone by the clear.
fn is_stem_directory(directory: &Path) -> bool {
    STEM_FILE_NAMES
        .iter()
        .any(|name| directory.join(name).is_file())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stem_paths_for_uses_expected_filenames() {
        let root = PathBuf::from("/tmp/stems");
        let track = TrackId::new();
        let paths = stem_paths_for(&root, track);

        // Every path must end in the expected stem name + .flac.
        assert!(paths.vocals.ends_with("vocals.flac"));
        assert!(paths.drums.ends_with("drums.flac"));
        assert!(paths.bass.ends_with("bass.flac"));
        assert!(paths.other.ends_with("other.flac"));
    }

    #[test]
    fn all_exist_returns_false_when_files_are_missing() {
        let root = PathBuf::from("/tmp/stems");
        let track = TrackId::new();
        let paths = stem_paths_for(&root, track);
        // Files don't actually exist — should report false.
        assert!(!paths.all_exist());
    }

    #[test]
    fn cache_size_on_empty_dir_is_zero() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(cache_size_bytes(dir.path()), 0);
    }

    /// Write a file with the given content under the folder.
    fn write_file(path: &Path, content: &[u8]) {
        std::fs::create_dir_all(path.parent().expect("the file has a folder"))
            .expect("the folder is created");
        std::fs::write(path, content).expect("the file is written");
    }

    #[test]
    fn clear_cache_removes_the_stems_and_keeps_everything_else() {
        let root = tempfile::tempdir().expect("tempdir");

        // The stems of two tracks.
        let first = root.path().join("track-one");
        write_file(&first.join("vocals.flac"), &[0_u8; 16]);
        write_file(&first.join("drums.flac"), &[0_u8; 16]);
        write_file(&first.join("bass.flac"), &[0_u8; 16]);
        write_file(&first.join("other.flac"), &[0_u8; 16]);
        let second = root.path().join("track-two");
        write_file(&second.join("vocals.flac"), &[0_u8; 8]);

        // A file and a folder that do not belong to the stems.
        write_file(&root.path().join("notes.txt"), b"keep me");
        write_file(&root.path().join("misc").join("readme.txt"), b"keep me too");

        let freed = clear_cache(root.path()).expect("the cache is cleared");

        // Four files of 16 bytes and one file of 8 bytes.
        assert_eq!(freed, 72);
        assert!(!first.exists());
        assert!(!second.exists());
        assert!(root.path().join("notes.txt").is_file());
        assert!(root.path().join("misc").join("readme.txt").is_file());
    }

    #[test]
    fn clear_cache_on_a_missing_folder_frees_nothing() {
        let root = tempfile::tempdir().expect("tempdir");
        let missing = root.path().join("does-not-exist");

        assert_eq!(
            clear_cache(&missing).expect("a missing cache is not an error"),
            0
        );
    }
}
