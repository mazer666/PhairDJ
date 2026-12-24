// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/beatgrid.rs — the beatgrid of a deck.
//!
//! Three things happen here:
//!
//!   * a track that is loaded gets the beatgrid it already has in the
//!     library; a track without one is analysed in the background;
//!   * the result of an analysis fills the deck and is stored in the
//!     library;
//!   * the user corrects the tempo of a deck by hand; the value is
//!     stored as a manual override and wins over the detected one
//!     (BPM-003).
//!
//! The analysis runs on a worker thread; the window never waits for it.

use std::path::{Path, PathBuf};

use iced::Task;
use phairdj_core::TrackId;
use phairdj_library::{BeatgridRecord, Library};

use crate::analysis::{self, AnalysisOutcome};

use super::{deck_label, DjMessage, DjState, LoadedTrack};

/// The factor of the halved tempo.
const HALF: f32 = 0.5;

/// The factor of the doubled tempo.
const DOUBLE: f32 = 2.0;

/// Prepare the beatgrid of a track that was loaded onto a deck.
///
/// The stored grid is used when it still belongs to the file on the
/// deck.  Otherwise the file is analysed in the background and the
/// result arrives later as `DjMessage::AnalysisReady`.
pub(super) fn prepare_beatgrid(
    state: &mut DjState,
    deck: u32,
    track: &LoadedTrack,
) -> Task<DjMessage> {
    let Some(track_id) = track.track_id else {
        // A track without an identifier has no row in the library and
        // therefore no beatgrid to read.
        return Task::none();
    };

    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return Task::none();
    };

    let library = match Library::open(&library_path) {
        Ok(library) => library,
        Err(error) => {
            state
                .errors
                .push(format!("The library could not be opened ({error})."));
            return Task::none();
        }
    };

    let stored = match library.get_beatgrid(track_id) {
        Ok(stored) => stored,
        Err(error) => {
            state
                .errors
                .push(format!("The beatgrid could not be read ({error})."));
            return Task::none();
        }
    };

    let Some(record) = stored else {
        return start_analysis(deck, track_id, track.path.clone());
    };

    if is_stale(&record, track) {
        // The file changed since the grid was computed: the stored grid
        // belongs to another version of the file and is dropped.
        if let Some(hash) = track.content_hash.as_deref() {
            if let Err(error) = library.invalidate_stale_beatgrid(track_id, hash) {
                state.errors.push(format!(
                    "The stale beatgrid could not be dropped ({error})."
                ));
            }
        }
        return start_analysis(deck, track_id, track.path.clone());
    }

    apply_beatgrid(state, deck, &record);
    Task::none()
}

/// True when the stored grid belongs to another version of the file.
///
/// A track without a content hash cannot be compared; its grid is kept.
fn is_stale(record: &BeatgridRecord, track: &LoadedTrack) -> bool {
    match (track.content_hash.as_deref(), record.content_hash.as_str()) {
        (Some(hash), stored) if !stored.is_empty() => hash != stored,
        _ => false,
    }
}

/// Show a stored beatgrid on a deck.
fn apply_beatgrid(state: &mut DjState, deck: u32, record: &BeatgridRecord) {
    if let Some(slot) = state.deck_mut(deck) {
        slot.bpm = record.bpm;
        slot.first_beat_frame = Some(record.first_beat_frame);
        slot.sample_rate = record.sample_rate;
        slot.beatgrid_reliable = record.reliable;
    }

    // A new tempo changes the delay of the echo of the deck.
    state.resync_echo_delay(deck);
}

/// Analyse a file in the background.
fn start_analysis(deck: u32, track_id: TrackId, path: PathBuf) -> Task<DjMessage> {
    analysis::analysis_task(path.clone()).map(move |result| DjMessage::AnalysisReady {
        deck,
        track_id,
        path: path.clone(),
        result,
    })
}

/// Fill a deck with the result of an analysis.
///
/// The grid is stored in the library first; the deck is only filled when
/// it still holds the analysed track.  An analysis that finishes after
/// another track was loaded changes nothing.
pub(super) fn apply_analysis(
    state: &mut DjState,
    deck: u32,
    track_id: TrackId,
    path: PathBuf,
    result: AnalysisOutcome,
) {
    match result {
        Ok(analysis) => {
            let stored = match state.library_path().map(Path::to_path_buf) {
                Some(library_path) => {
                    analysis::persist_beatgrid(&library_path, track_id, &analysis)
                }
                // Without a database there is nothing to store; the deck
                // still shows what the analysis found.
                None => Ok(true),
            };

            match stored {
                Ok(true) => fill_deck(state, deck, track_id, &path, &analysis),
                // A grid the user stated by hand wins over the detected
                // one; the deck keeps the manual value.
                Ok(false) => {}
                Err(error) => state.errors.push(format!(
                    "The beatgrid of the track could not be stored ({error})."
                )),
            }
        }
        Err(error) => {
            if let Some(library_path) = state.library_path().map(Path::to_path_buf) {
                if let Err(failure) = analysis::persist_failure(&library_path, track_id, &error) {
                    state.errors.push(format!(
                        "The reason of the failure could not be stored ({failure})."
                    ));
                }
            }
            state
                .errors
                .push(format!("The track could not be analysed ({error})."));
        }
    }
}

/// Write the result of an analysis onto the deck.
///
/// The deck is only changed when it still holds the analysed track.
fn fill_deck(
    state: &mut DjState,
    deck: u32,
    track_id: TrackId,
    path: &Path,
    analysis: &phairdj_audio::TrackAnalysis,
) {
    let filled = match state.deck_mut(deck) {
        Some(slot) => {
            if slot.track_id != Some(track_id) || slot.path.as_deref() != Some(path) {
                false
            } else {
                slot.bpm = analysis.bpm;
                slot.first_beat_frame = Some(analysis.first_beat_frame);
                slot.sample_rate = analysis.sample_rate;
                slot.beatgrid_reliable = analysis.reliable;
                true
            }
        }
        None => false,
    };

    if filled {
        // A new tempo changes the delay of the echo of the deck.
        state.resync_echo_delay(deck);
    }
}

/// Change the tempo of a deck by a factor.
///
/// The new value is stored as a manual beatgrid override: it survives a
/// restart and wins over the detected tempo (BPM-003).
pub(super) fn scale_bpm(state: &mut DjState, deck: u32, factor: f32) {
    let (bpm, track_id, first_beat_frame, sample_rate) = match state.deck_at(deck as usize) {
        Some(slot) => (
            slot.bpm,
            slot.track_id,
            slot.first_beat_frame.unwrap_or(0),
            slot.sample_rate,
        ),
        None => return,
    };

    if bpm <= 0.0 {
        state.notice = Some(format!(
            "The tempo of deck {} is unknown.",
            deck_label(deck)
        ));
        return;
    }

    let new_bpm = bpm * factor;

    // The grid refers to the sample rate of the file; without a known
    // rate the rate of the engine is the best guess available.
    let grid_rate = if sample_rate > 0 {
        sample_rate
    } else {
        state.sample_rate()
    };

    if let (Some(track_id), Some(library_path)) =
        (track_id, state.library_path().map(Path::to_path_buf))
    {
        let stored = Library::open(&library_path).and_then(|library| {
            library.set_manual_beatgrid_override(track_id, new_bpm, first_beat_frame, grid_rate)
        });

        if let Err(error) = stored {
            state.errors.push(format!(
                "The manual tempo of deck {} could not be stored ({error}).",
                deck_label(deck)
            ));
        }
    }

    if let Some(slot) = state.deck_mut(deck) {
        slot.bpm = new_bpm;
    }

    // A new tempo changes the delay of the echo of the deck.
    state.resync_echo_delay(deck);

    state.notice = Some(format!(
        "The tempo of deck {} is now {:.1} BPM.",
        deck_label(deck),
        new_bpm
    ));
}

/// Halve the tempo of a deck.
pub(super) fn halve_bpm(state: &mut DjState, deck: u32) {
    scale_bpm(state, deck, HALF);
}

/// Double the tempo of a deck.
pub(super) fn double_bpm(state: &mut DjState, deck: u32) {
    scale_bpm(state, deck, DOUBLE);
}
