// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Progress and status model for stem-separation jobs.
///
/// # Design
///
/// Every state change of an analysis job is published as a `StemStatus`
/// event.  The UI subscribes to a stream of `(TrackId, StemStatus)` pairs
/// and updates the progress chip in the library list accordingly.
///
/// The vocabulary lives in its own module so that the queue (scheduling),
/// the job description (payload) and the status model can evolve
/// independently of each other.
use crate::paths::StemPaths;

/// Current analysis status for a single track.
///
/// The UI subscribes to a stream of `(TrackId, StemStatus)` events and
/// updates the progress chip in the library list accordingly.
///
/// The vocabulary has no state for a download of the model: a
/// separation never downloads the weights.  The download is an action
/// of the user and lives in the application, not in the queue.
#[derive(Debug, Clone)]
pub enum StemStatus {
    /// Job is waiting in the queue.
    Pending,
    /// Analysis is running; `progress` is a value in [0.0, 1.0].
    Running { progress: f32 },
    /// All four stem files are cached on disk.
    Cached { paths: StemPaths },
    /// Analysis failed; the human-readable reason is in `reason`.
    Failed { reason: String },
}
