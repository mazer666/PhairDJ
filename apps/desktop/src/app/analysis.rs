// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/analysis.rs — the analysis of the tracks that have no tempo yet.
//!
//! The user asks for it with the button of the library panel.  The
//! tracks are analysed one after the other: one file at a time keeps the
//! machine responsive, and the result of every track is stored as soon
//! as it is there (BPM-001).

use std::path::PathBuf;

use iced::Task;
use phairdj_core::TrackId;
use phairdj_library::AnalysisState;

use crate::analysis::{self, AnalysisOutcome};

use super::{AppState, Message};

/// A track that waits for its analysis.
#[derive(Debug, Clone)]
pub struct PendingAnalysis {
    /// The track that waits.
    pub track_id: TrackId,
    /// The file of the track.
    pub path: PathBuf,
}

/// Analyse every track of the list that has no tempo.
///
/// The queue is filled with the tracks that have no tempo; the analysis
/// of the first one starts right away.
pub(super) fn start_pending_analysis(state: &mut AppState) -> Task<Message> {
    let pending: Vec<PendingAnalysis> = state
        .tracks
        .iter()
        .filter(|track| track.bpm.is_none())
        .map(|track| PendingAnalysis {
            track_id: track.id,
            path: PathBuf::from(track.path.clone()),
        })
        .collect();

    state.analysis_queue = pending.into_iter().rev().collect();
    state.analysing = !state.analysis_queue.is_empty();

    if state.analysis_queue.is_empty() {
        state.settings_notice = Some("Every track of the library already has a tempo.".to_string());
    }

    next_analysis(state)
}

/// Analyse the next track of the queue.
fn next_analysis(state: &mut AppState) -> Task<Message> {
    let Some(pending) = state.analysis_queue.pop() else {
        state.analysing = false;
        return Task::none();
    };

    analysis::analysis_task(pending.path.clone()).map(move |result| Message::AnalysisFinished {
        track_id: pending.track_id,
        path: pending.path.clone(),
        result,
    })
}

/// Store the result of an analysis and continue with the next track.
///
/// The beatgrid of the track is written to the library and the list
/// shows the new tempo.  A track that cannot be analysed ends in the
/// failed state with a reason.
pub(super) fn finish_analysis(
    state: &mut AppState,
    track_id: TrackId,
    path: PathBuf,
    result: AnalysisOutcome,
) -> Task<Message> {
    let library_path = state.library_path.clone();

    match result {
        Ok(analysis) => match analysis::persist_beatgrid(&library_path, track_id, &analysis) {
            Ok(true) => state.set_track_analysis(track_id, Some(analysis.bpm), AnalysisState::Done),
            // A grid the user stated by hand wins over the detected one.
            Ok(false) => {}
            Err(error) => state.last_error = Some(error),
        },
        Err(error) => {
            let _ = analysis::persist_failure(&library_path, track_id, &error);
            state.set_track_analysis(track_id, None, AnalysisState::Failed);
            state.last_error = Some(format!(
                "{} could not be analysed ({error}).",
                path.display()
            ));
        }
    }

    next_analysis(state)
}
