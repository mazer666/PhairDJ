// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/analysis.rs — the analysis of the tracks that have no tempo yet.
//!
//! The user asks for it with the button of the library panel.  The
//! tracks are analysed one after the other: one file at a time keeps the
//! machine responsive, and the result of every track is stored as soon
//! as it is there (BPM-001).
//!
//! A track is analysed when it has no tempo *or* no musical key *or* no
//! loudness: the badge of the Camelot wheel and the harmonic filter need
//! the key, and the auto gain needs the loudness, so a track without one
//! of them is not finished yet.

use std::path::PathBuf;

use iced::Task;
use phairdj_audio::TrackAnalysis;
use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, Track};

use crate::analysis::{self, AnalysisOutcome, TempoOutcome};

use super::{AppState, Message};

/// A track that waits for its analysis.
#[derive(Debug, Clone)]
pub struct PendingAnalysis {
    /// The track that waits.
    pub track_id: TrackId,
    /// The file of the track.
    pub path: PathBuf,
}

/// Whether a track still misses one of the numbers the studio needs.
///
/// A track is finished when it carries a tempo, a key and a loudness
/// measurement.  The rule lives here, so that the button of the library
/// panel and the count of the panel of the settings cannot drift apart.
pub(super) fn needs_analysis(track: &Track) -> bool {
    track.bpm.is_none() || track.key.is_none() || track.loudness_lufs.is_none()
}

/// Analyse every track of the list that is not finished yet.
///
/// The queue is filled with the tracks that miss a tempo, a key or a
/// loudness; the analysis of the first one starts right away.
pub(super) fn start_pending_analysis(state: &mut AppState) -> Task<Message> {
    let pending: Vec<PendingAnalysis> = state
        .tracks
        .iter()
        .filter(|track| needs_analysis(track))
        .map(|track| PendingAnalysis {
            track_id: track.id,
            path: PathBuf::from(track.path.clone()),
        })
        .collect();

    state.analysis_queue = pending.into_iter().rev().collect();
    state.analysing = !state.analysis_queue.is_empty();

    if state.analysis_queue.is_empty() {
        state.settings_notice = Some(
            "Every track of the library already has a tempo, a key and a loudness.".to_string(),
        );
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
        Ok(output) => {
            // The key is stored even when the tempo was stated by hand:
            // the manual value concerns the tempo, not the key.
            if let Some(key) = output.key.as_deref() {
                if let Err(error) = analysis::persist_key(&library_path, track_id, key) {
                    state.last_error = Some(error);
                }
                set_track_key(state, track_id, key);
            }

            // The loudness belongs to the track: the auto gain reads it
            // for every deck the track is loaded onto.
            if let Err(error) =
                analysis::persist_loudness(&library_path, track_id, &output.analysis)
            {
                state.last_error = Some(error);
            }
            set_track_loudness(state, track_id, &output.analysis);

            match analysis::persist_beatgrid(&library_path, track_id, &output.analysis) {
                Ok(true) => set_track_analysis(
                    state,
                    track_id,
                    Some(output.analysis.bpm),
                    AnalysisState::Done,
                ),
                // A grid the user stated by hand wins over the detected one.
                Ok(false) => {}
                Err(error) => state.last_error = Some(error),
            }
        }
        Err(error) => {
            let _ = analysis::persist_failure(&library_path, track_id, &error);
            set_track_analysis(state, track_id, None, AnalysisState::Failed);
            state.last_error = Some(format!(
                "{} could not be analysed ({error}).",
                path.display()
            ));
        }
    }

    next_analysis(state)
}

/// Write the result of the analysis of a deck into the list.
///
/// The tempo and the state of the track are written into the list, and
/// the key the engine found is stored in the library and shown in the
/// list, so that the badge of the Camelot wheel and the harmonic filter
/// know the key of the track.
pub(super) fn apply_deck_analysis(
    state: &mut AppState,
    track_id: TrackId,
    result: TempoOutcome,
    key: Option<String>,
) {
    match result {
        Ok(measurement) => {
            set_track_analysis(state, track_id, Some(measurement.bpm), AnalysisState::Done);

            // The loudness belongs to the track: the auto gain reads it
            // for every deck the track is loaded onto.
            if let Err(error) =
                analysis::persist_loudness(&state.library_path, track_id, &measurement)
            {
                state.last_error = Some(error);
            }
            set_track_loudness(state, track_id, &measurement);

            if let Some(key) = key.as_deref() {
                if let Err(error) = analysis::persist_key(&state.library_path, track_id, key) {
                    state.last_error = Some(error);
                }
                set_track_key(state, track_id, key);
            }
        }
        Err(_) => set_track_analysis(state, track_id, None, AnalysisState::Failed),
    }
}

/// Write the key of a track into the list.
///
/// The list is sorted again, so the badge of the key is visible at once
/// and the harmonic filter can use the key of the track.
fn set_track_key(state: &mut AppState, track_id: TrackId, key: &str) {
    for track in state.tracks.iter_mut() {
        if track.id == track_id {
            track.key = Some(key.to_string());
        }
    }

    // The analysis runs in the background: the list is not pulled away
    // from the DJ while the machine works.  The list follows the
    // selection when the DJ moves it.
    let _ = state.recompute_visible();
}

/// Write the loudness of a track into the list.
///
/// The list shows the measured loudness, so the DJ sees how loud a
/// track is before it is loaded onto a deck.
fn set_track_loudness(state: &mut AppState, track_id: TrackId, analysis: &TrackAnalysis) {
    for track in state.tracks.iter_mut() {
        if track.id == track_id {
            track.loudness_lufs = analysis.integrated_lufs.filter(|value| value.is_finite());
            track.peak_dbfs = analysis.peak_dbfs.filter(|value| value.is_finite());
            track.true_peak_dbfs = analysis.true_peak_dbfs.filter(|value| value.is_finite());
        }
    }

    // The analysis runs in the background: the list is not pulled away
    // from the DJ while the machine works.  The list follows the
    // selection when the DJ moves it.
    let _ = state.recompute_visible();
}

/// Write the result of an analysis into the track list.
///
/// The tempo and the analysis state of the track are updated and the
/// list is sorted again, so the user sees the new value at once.
fn set_track_analysis(
    state: &mut AppState,
    track_id: TrackId,
    bpm: Option<f32>,
    analysis_state: AnalysisState,
) {
    for track in state.tracks.iter_mut() {
        if track.id == track_id {
            track.bpm = bpm;
            track.analysis_state = analysis_state;
        }
    }

    // The analysis runs in the background: the list is not pulled away
    // from the DJ while the machine works.  The list follows the
    // selection when the DJ moves it.
    let _ = state.recompute_visible();
}
