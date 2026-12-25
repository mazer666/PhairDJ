// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/beatgrid_edit.rs — the manual editing of the beatgrid of a deck.
//!
//! Two actions change the grid of a deck by hand:
//!
//!   * the downbeat is put under the playhead: the DJ hears where the
//!     beat is and says so; the grid of the deck follows;
//!   * the grid is shifted by a few milliseconds: the detector was a
//!     little off, and the fine correction brings it back.
//!
//! Both write the first beat of the grid onto the deck and store it in
//! the library as a manual override.  The tempo and the hash of the file
//! stay as they are: only the place of the first beat moves.  The
//! override wins over the detected grid and survives a restart
//! (BPM-003).
//!
//! The frames of the grid are counted in the sample rate of the file,
//! the playhead of the deck in the sample rate of the engine.  Every
//! number is brought into the rate of the grid before it is compared.

use std::path::Path;

use phairdj_core::TrackId;
use phairdj_library::{BeatgridRecord, Library};

use super::beatgrid::to_rate;
use super::types::DeckState;
use super::{deck_label, DjState};

/// The step of one fine shift of the beatgrid, in milliseconds.
///
/// The shift moves the grid of a deck a little to the left or to the
/// right: it is the fine correction of a grid that is a little off.
pub const BEATGRID_SHIFT_MS: i32 = 10;

/// The beatgrid of a deck, counted in the sample rate of the file.
struct Grid {
    /// The frame of the first beat of the grid.
    first_beat_frame: Option<u64>,
    /// The sample rate the frames of the grid refer to.
    rate: u32,
    /// The last frame of the track, in the rate of the grid.
    ///
    /// `None` when the length of the track is not known; the grid is
    /// then only limited by the start of the track.
    last_frame: Option<u64>,
    /// The playhead of the deck, in the rate of the grid.
    playhead: u64,
    /// The tempo of the track.
    bpm: f32,
    /// The track the grid belongs to.
    track_id: Option<TrackId>,
    /// The hash of the file the grid was computed from.
    content_hash: Option<String>,
}

/// Put the downbeat of a deck under the playhead.
///
/// The playhead is the place the DJ calls the downbeat; the first beat
/// of the grid moves there.  The ticks of the waveform, the counter of
/// the bars and the phase of the deck follow the grid at once.
pub(super) fn set_downbeat(state: &mut DjState, deck: usize) {
    let deck_number = deck as u32;

    // The deck reads the engine again, so the place of the playhead is
    // the one the DJ sees and not the one of the last tick.
    state.refresh();

    let Some(slot) = state.deck_at(deck) else {
        return;
    };

    if !slot.is_loaded() {
        state.notice = Some(format!("Deck {} holds no track.", deck_label(deck_number)));
        return;
    }

    let Some(grid) = grid_of(state, slot) else {
        state.notice = Some(format!(
            "The beatgrid of deck {} has no sample rate.",
            deck_label(deck_number)
        ));
        return;
    };

    if grid.bpm <= 0.0 {
        state.notice = Some(format!(
            "The tempo of deck {} is unknown.",
            deck_label(deck_number)
        ));
        return;
    }

    // The downbeat cannot lie behind the end of the track.
    let target = match grid.last_frame {
        Some(last_frame) => grid.playhead.min(last_frame),
        None => grid.playhead,
    };

    apply(state, deck, &grid, target);

    state.notice = Some(format!(
        "The downbeat of deck {} is set here.",
        deck_label(deck_number)
    ));
}

/// Shift the beatgrid of a deck by a number of milliseconds.
///
/// A positive delta moves the first beat of the grid later, a negative
/// delta moves it earlier.  The shift is stored as a manual override,
/// so it survives a restart (BPM-003).
pub(super) fn shift_beatgrid(state: &mut DjState, deck: usize, delta_ms: i32) {
    let deck_number = deck as u32;

    let Some(slot) = state.deck_at(deck) else {
        return;
    };

    let Some(grid) = grid_of(state, slot) else {
        state.notice = Some(format!(
            "The beatgrid of deck {} has no sample rate.",
            deck_label(deck_number)
        ));
        return;
    };

    let Some(first_beat) = grid.first_beat_frame else {
        state.notice = Some(format!(
            "The beatgrid of deck {} is not known.",
            deck_label(deck_number)
        ));
        return;
    };

    let delta_frames = (delta_ms as f64 / 1000.0 * grid.rate as f64).round() as i64;
    let shifted = (first_beat as i64 + delta_frames).max(0) as u64;

    // The first beat may not lie behind the end of the track.
    let target = match grid.last_frame {
        Some(last_frame) => shifted.min(last_frame),
        None => shifted,
    };

    apply(state, deck, &grid, target);

    state.notice = Some(format!(
        "The beatgrid of deck {} moved {:+} ms.",
        deck_label(deck_number),
        delta_ms
    ));
}

/// Read the beatgrid of a deck, counted in the sample rate of the file.
///
/// `None` when neither the file nor the engine names a sample rate: the
/// frames of the grid would then have no meaning.
fn grid_of(state: &DjState, slot: &DeckState) -> Option<Grid> {
    let engine_rate = state.sample_rate();

    // The grid of a file can live in another sample rate than the
    // engine; without a known rate the rate of the engine is the best
    // guess available.
    let rate = if slot.sample_rate > 0 {
        slot.sample_rate
    } else {
        engine_rate
    };

    if rate == 0 {
        return None;
    }

    let last_frame = if slot.total_frames > 0 {
        Some(to_rate(slot.total_frames, engine_rate, rate).saturating_sub(1))
    } else {
        None
    };

    Some(Grid {
        first_beat_frame: slot.first_beat_frame,
        rate,
        last_frame,
        playhead: to_rate(slot.position_frames, engine_rate, rate),
        bpm: slot.bpm,
        track_id: slot.track_id,
        content_hash: slot.content_hash.clone(),
    })
}

/// Put a new first beat of the grid onto the deck and into the library.
fn apply(state: &mut DjState, deck: usize, grid: &Grid, first_beat_frame: u64) {
    store(state, deck, grid, first_beat_frame);

    if let Some(slot) = state.deck_mut(deck as u32) {
        slot.first_beat_frame = Some(first_beat_frame);
    }

    // The phrases of the track stand on the grid; a new grid moves them
    // (BPM-004).
    super::phrases::refresh_phrases(state, deck as u32);

    // A deck that is locked onto this one follows the new grid.
    state.refresh_sync_locks();
}

/// Store the grid of a deck as a manual override.
///
/// The tempo and the hash of the file stay as they are: only the place
/// of the first beat moves.  A deck without a known tempo has no grid
/// to store; the change stays on the deck until the analysis is done.
fn store(state: &mut DjState, deck: usize, grid: &Grid, first_beat_frame: u64) {
    let Some(track_id) = grid.track_id else {
        return;
    };

    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        // Without a database there is nothing to store; the deck still
        // shows the grid the DJ asked for.
        return;
    };

    if grid.bpm <= 0.0 {
        return;
    }

    let stored = Library::open(&library_path).and_then(|library| {
        // The stored grid carries the tempo and the hash of the file;
        // they are kept, so that the override only moves the first
        // beat.
        let stored = library.get_beatgrid(track_id)?;

        // The hash of the file belongs to the track in the library; it
        // is the reference that drops the grid when the file changes.
        let track_hash = library
            .get_track(track_id)
            .ok()
            .and_then(|track| track.content_hash);

        let record = BeatgridRecord {
            track_id,
            bpm: stored.as_ref().map_or(grid.bpm, |record| record.bpm),
            first_beat_frame,
            sample_rate: grid.rate,
            // A grid the user stated by hand is authoritative.
            reliable: true,
            manual_override: true,
            content_hash: stored.map_or_else(
                || {
                    track_hash
                        .or_else(|| grid.content_hash.clone())
                        .unwrap_or_default()
                },
                |record| record.content_hash,
            ),
            updated_at: 0,
        };

        library.set_beatgrid(&record)
    });

    if let Err(error) = stored {
        state.errors.push(format!(
            "The manual beatgrid of deck {} could not be stored ({error}).",
            deck_label(deck as u32)
        ));
    }
}
