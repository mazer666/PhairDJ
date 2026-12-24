// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! analysis.rs — Offline analysis of an audio file (tempo and beatgrid start).
//!
//! The analysis decodes the file locally and estimates its tempo with the
//! native detector.  It needs neither an engine instance nor an audio
//! device, so the import pipeline can analyse a track in the background
//! while the application is running.  Nothing leaves the machine.

use std::ffi::CString;
use std::path::Path;

use crate::ffi;
use crate::types::{self, BridgeError, Result, TrackAnalysis};
use crate::Engine;

/// Analyse an audio file offline.
///
/// The file is decoded and analysed locally; no network access is involved.
/// The call is blocking, so it belongs on a worker thread.
///
/// Returns `BridgeError::Io` when the file cannot be opened or decoded and
/// `BridgeError::BadPath` when the path contains a NUL byte.
pub fn analyse_file(path: &Path) -> Result<TrackAnalysis> {
    let cpath = CString::new(path.to_string_lossy().as_ref()).map_err(|_| BridgeError::BadPath)?;
    ffi::analyse_file(&cpath).map_err(types::error_from_result)
}

/// Analyse an audio file offline and return the name of its musical key.
///
/// The key is estimated locally from a chroma profile of the file; no
/// network access is involved.  The name uses the spelling the Camelot
/// notation works with, for example `C`, `F#m` or `Am`.
///
/// The call is blocking, so it belongs on a worker thread.
///
/// Returns `BridgeError::Io` when the file cannot be opened or decoded and
/// `BridgeError::BadPath` when the path contains a NUL byte.
pub fn analyse_file_key(path: &Path) -> Result<String> {
    let cpath = CString::new(path.to_string_lossy().as_ref()).map_err(|_| BridgeError::BadPath)?;
    ffi::analyse_file_key(&cpath).map_err(types::error_from_result)
}

impl Engine {
    /// Analyse an audio file offline and return its tempo and beatgrid start.
    ///
    /// The engine instance is not used by the analysis itself; the method
    /// exists so that the deck code reaches the analysis through the same
    /// façade as the other engine operations.
    pub fn analyse_file(&self, path: &Path) -> Result<TrackAnalysis> {
        crate::analyse_file(path)
    }

    /// Analyse an audio file offline and return the name of its musical key.
    ///
    /// The engine instance is not used by the analysis itself; the method
    /// exists so that the deck code reaches the analysis through the same
    /// façade as the other engine operations.
    pub fn analyse_file_key(&self, path: &Path) -> Result<String> {
        crate::analyse_file_key(path)
    }
}
