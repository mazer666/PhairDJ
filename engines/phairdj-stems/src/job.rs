// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Job descriptions handed to the stem-separation queue.
///
/// Two views on the same work exist:
///   - `QueueJob` — the public, owned description the application layer
///     uses when it submits work via `StemService::submit()`.
///   - `StemJob`  — the crate-private record the background worker
///     consumes.
use std::path::PathBuf;

use phairdj_core::types::TrackId;

/// A job submitted to the stem separation queue.
///
/// Used by `StemService::submit()` from the application layer.
#[derive(Debug)]
pub struct QueueJob {
    /// Which track to analyse.
    pub track: TrackId,
    /// Absolute path to the source audio file.
    pub path: PathBuf,
}

/// Internal representation of one analysis job.
#[derive(Debug)]
pub(crate) struct StemJob {
    /// Which track to analyse.
    pub(crate) track_id: TrackId,
    /// Absolute path to the source audio file.
    pub(crate) source_path: PathBuf,
}
