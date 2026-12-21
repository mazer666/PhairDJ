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
#[derive(Debug, Clone)]
pub enum StemStatus {
    /// Job is waiting in the queue.
    Pending,
    /// The AI model is missing and being downloaded; `progress` in [0.0, 1.0].
    ModelDownloading { progress: f32 },
    /// Analysis is running; `progress` is a value in [0.0, 1.0].
    Running { progress: f32 },
    /// All four stem files are cached on disk.
    Cached { paths: StemPaths },
    /// Analysis failed; the human-readable reason is in `reason`.
    Failed { reason: String },
}
