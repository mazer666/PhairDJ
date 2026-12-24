// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! analysis.rs — the offline analysis of a track and the storage of its grid.
//!
//! The analysis decodes a file locally and estimates its tempo with the
//! real engine.  It is blocking, so it runs on a worker thread and never
//! on the thread that draws the window.
//!
//! Three things are stored afterwards: the beatgrid of the track, the
//! musical key the engine found (when it found one) and, when the
//! analysis failed, the reason of the failure.  All of them live in the
//! library of the user; nothing leaves the machine (BPM-001, BPM-002).

use std::path::{Path, PathBuf};

use iced::Task;
use phairdj_audio::TrackAnalysis;
use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, BeatgridRecord, Library};

/// What the analysis of a file found out.
///
/// The tempo analysis of the engine and, when the engine could read it,
/// the musical key of the track.
#[derive(Debug, Clone)]
pub struct AnalysisOutput {
    /// The tempo analysis of the engine.
    pub analysis: TrackAnalysis,
    /// The musical key of the track, when the engine found one.
    pub key: Option<String>,
}

/// The outcome of an offline analysis.
///
/// A failure carries the reason of the engine, so the user learns why a
/// track could not be analysed.
pub type AnalysisOutcome = Result<AnalysisOutput, String>;

/// The outcome of the tempo analysis of a file.
pub type TempoOutcome = Result<TrackAnalysis, String>;

/// Analyse a file in the background.
///
/// The task returns the outcome of the analysis; the caller decides what
/// to do with it.
pub fn analysis_task(path: PathBuf) -> Task<AnalysisOutcome> {
    Task::perform(async move { analyse_offline(path).await }, |outcome| {
        outcome
    })
}

/// Analyse a file on a worker thread.
///
/// The analysis is a blocking call into the native engine, so it must not
/// run on the thread of the window.
async fn analyse_offline(path: PathBuf) -> AnalysisOutcome {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();

    std::thread::spawn(move || {
        let outcome = match phairdj_audio::analyse_file(&path) {
            Ok(analysis) => Ok(AnalysisOutput {
                analysis,
                // The key is a second reading of the same file.  It is
                // optional: a file whose key cannot be found still has a
                // tempo, and the track is kept in the library.
                key: phairdj_audio::analyse_file_key(&path).ok(),
            }),
            Err(error) => Err(error.to_string()),
        };
        let _ = sender.send(outcome);
    });

    receiver
        .await
        .ok()
        .unwrap_or_else(|| Err("The analysis did not finish.".to_string()))
}

/// Store the beatgrid of an analysis in the library.
///
/// Returns `true` when the detected values were written.  A beatgrid the
/// user stated by hand is kept: the manual value wins over the detected
/// one (BPM-003).
pub fn persist_beatgrid(
    library_path: &Path,
    track_id: TrackId,
    analysis: &TrackAnalysis,
) -> Result<bool, String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;

    if let Some(existing) = library
        .get_beatgrid(track_id)
        .map_err(|error| error.to_string())?
    {
        if existing.manual_override {
            return Ok(false);
        }
    }

    let content_hash = library
        .get_track(track_id)
        .map_err(|error| error.to_string())?
        .content_hash
        .unwrap_or_default();

    let mut record = BeatgridRecord::detected(
        track_id,
        analysis.bpm,
        analysis.first_beat_frame,
        analysis.sample_rate,
        content_hash,
    );
    record.reliable = analysis.reliable;

    library
        .set_beatgrid(&record)
        .map_err(|error| error.to_string())?;
    Ok(true)
}

/// Store the musical key of a track in the library.
///
/// The key belongs to the track, not to the deck it was played on: it is
/// written for every track the engine found one for.
pub fn persist_key(library_path: &Path, track_id: TrackId, key: &str) -> Result<(), String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .set_key(track_id, key)
        .map_err(|error| error.to_string())
}

/// Store the reason of a failed analysis in the library.
///
/// A track that cannot be analysed ends in the failed state with a reason
/// and the application stays usable (BPM-001).
pub fn persist_failure(library_path: &Path, track_id: TrackId, reason: &str) -> Result<(), String> {
    let library = Library::open(library_path).map_err(|error| error.to_string())?;
    library
        .set_analysis_state_with_reason(track_id, AnalysisState::Failed, Some(reason))
        .map_err(|error| error.to_string())
}
