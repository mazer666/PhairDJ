// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! io.rs — the reads and writes of the shell.
//!
//! Every function here talks to the real library or to the real settings
//! file. The shell never fabricates a result.

use std::path::{Path, PathBuf};

use phairdj_core::config::Settings;
use phairdj_core::TrackId;
use phairdj_library::{
    Library, LibraryCacheStats, ManualCrate, Query, RemovalReport, ScanOptions, ScanReport,
    SmartCrate, SmartCrateFilter,
};

use super::{LoadedTracks, TRACK_LIST_LIMIT};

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

/// Read the smart crates of the library.
pub fn load_smart_crates(library_path: &Path) -> Result<Vec<SmartCrate>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .list_smart_crates()
        .map_err(|error| error.to_string())
}

/// Save a smart crate and read the crates of the library again.
///
/// The list of the crates is the answer of the write: the chip of the
/// new crate appears with the name it has in the database.
pub fn save_smart_crate(
    library_path: &Path,
    name: &str,
    filter: &SmartCrateFilter,
) -> Result<Vec<SmartCrate>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .save_smart_crate(name, filter)
        .map_err(|error| error.to_string())?;
    library
        .list_smart_crates()
        .map_err(|error| error.to_string())
}

/// Delete a smart crate and read the crates of the library again.
pub fn delete_smart_crate(library_path: &Path, id: i64) -> Result<Vec<SmartCrate>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .delete_smart_crate(id)
        .map_err(|error| error.to_string())?;
    library
        .list_smart_crates()
        .map_err(|error| error.to_string())
}

/// Read the manual crates of the library.
pub fn load_manual_crates(library_path: &Path) -> Result<Vec<ManualCrate>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library.list_crates().map_err(|error| error.to_string())
}

/// Create a manual crate and read the crates of the library again.
pub fn create_manual_crate(library_path: &Path, name: &str) -> Result<Vec<ManualCrate>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .create_crate(name)
        .map_err(|error| error.to_string())?;
    library.list_crates().map_err(|error| error.to_string())
}

/// Delete a manual crate and read the crates of the library again.
pub fn delete_manual_crate(library_path: &Path, id: i64) -> Result<Vec<ManualCrate>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .delete_crate(id)
        .map_err(|error| error.to_string())?;
    library.list_crates().map_err(|error| error.to_string())
}

/// Read the members of a manual crate.
pub fn load_manual_crate_members(
    library_path: &Path,
    crate_id: i64,
) -> Result<Vec<TrackId>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .list_crate_track_ids(crate_id)
        .map_err(|error| error.to_string())
}

/// Add a track to a manual crate and read the members of the crate again.
pub fn add_track_to_manual_crate(
    library_path: &Path,
    crate_id: i64,
    track_id: TrackId,
) -> Result<Vec<TrackId>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .add_track_to_crate(crate_id, track_id)
        .map_err(|error| error.to_string())?;
    library
        .list_crate_track_ids(crate_id)
        .map_err(|error| error.to_string())
}

/// Remove a track from a manual crate and read the members again.
pub fn remove_track_from_manual_crate(
    library_path: &Path,
    crate_id: i64,
    track_id: TrackId,
) -> Result<Vec<TrackId>, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .remove_track_from_crate(crate_id, track_id)
        .map_err(|error| error.to_string())?;
    library
        .list_crate_track_ids(crate_id)
        .map_err(|error| error.to_string())
}

/// Scan every music folder of the library and import the audio files.
///
/// The library of a DJ can have more than one folder (Wave 51): the
/// folders are scanned one after the other and their results are added
/// up into one report.  A folder that does not exist is reported as a
/// failure of the scan and does not stop the other folders.
///
/// The answer is an error when none of the folders exists: there is
/// nothing to scan then.
pub fn scan_music_folders(
    library_path: &Path,
    roots: &[PathBuf],
    options: &ScanOptions,
) -> Result<ScanReport, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    let mut report = ScanReport::default();
    let mut scanned = 0usize;

    for root in roots {
        if !root.exists() {
            report
                .failed
                .push((root.clone(), "the folder does not exist".to_string()));
            continue;
        }

        match library.scan_folder(root, options) {
            Ok(one) => {
                add_report(&mut report, one);
                scanned += 1;
            }
            Err(error) => report.failed.push((root.clone(), error.to_string())),
        }
    }

    if scanned == 0 {
        let first = roots
            .first()
            .map(|root| root.display().to_string())
            .unwrap_or_else(|| "of the library".to_string());
        return Err(format!("The music folder {first} does not exist."));
    }

    Ok(report)
}

/// Add the result of one folder to the result of the whole scan.
fn add_report(report: &mut ScanReport, one: ScanReport) {
    report.scanned_files += one.scanned_files;
    report.imported += one.imported;
    report.skipped += one.skipped;
    report.duplicates += one.duplicates;
    report.failed.extend(one.failed);
}

/// Remove the tracks that no folder of the library covers any more.
///
/// The tracks that a deck plays are protected: they stay in the
/// library, so that the set of the DJ keeps playing while the cleanup
/// runs.  The audio files of the user are never touched.
///
/// The answer is the report of the cleanup: it names the tracks that
/// left the library and the tracks that stayed.
pub fn clean_orphan_tracks(
    library_path: &Path,
    roots: &[PathBuf],
    protected: &[TrackId],
) -> Result<RemovalReport, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .remove_tracks_outside_roots(roots, protected)
        .map_err(|error| error.to_string())
}

/// Write the settings to the user settings file.
///
/// The file is the one `Settings::save` would use, so the shell writes
/// exactly the file the loader reads.  The write is atomic and the
/// file belongs to the user alone.
///
/// The shell does not call this function itself: the one writer of the
/// settings file calls it (see `app/settings_writer.rs`), so that the
/// writes of the window keep their order.
pub fn save_settings(settings: &Settings, path: &Path) -> Result<(), String> {
    settings.save_to(path).map_err(|error| error.to_string())
}

/// Read the numbers of the cache of the library.
pub fn load_cache_stats(library_path: &Path) -> Result<LibraryCacheStats, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library.cache_stats().map_err(|error| error.to_string())
}

/// Clear the waveform cache of the library.
///
/// Only the waveforms are deleted; the tracks, the crates, the phrases,
/// the beatgrids and the measurements of the user stay.  The answer is
/// the number of the removed waveforms.
pub fn clear_waveform_cache(library_path: &Path) -> Result<usize, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .clear_waveform_cache()
        .map_err(|error| error.to_string())
}

/// The size of the stem cache of the user, in bytes.
///
/// The size is measured on the disk, because the stems live in files and
/// not in the database.
pub fn stems_cache_size(cache_root: &Path) -> u64 {
    phairdj_stems::paths::cache_size_bytes(&cache_root.join("stems"))
}

/// Clear the stem cache of the user.
///
/// Only the derived stem files are deleted: the tracks of the user, the
/// library and the separation model stay where they are.  The answer is
/// the number of bytes that were freed.
pub fn clear_stems_cache(cache_root: &Path) -> Result<u64, String> {
    phairdj_stems::paths::clear_cache(&cache_root.join("stems")).map_err(|error| error.to_string())
}
