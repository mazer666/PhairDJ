// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/nudge.rs — the nudge of the beatgrid of a deck.
//!
//! The detector of the beatgrid is right most of the time and a little
//! off the rest of the time: the first beat of the track then lies a
//! few milliseconds before or after the beat the DJ hears.  The nudge is
//! the fine correction of that: the grid of the deck is moved a little
//! to the left or to the right, in steps of ten milliseconds.
//!
//! The nudge moves the first beat of the grid; the playhead of the deck
//! stays where it is.  The first beat never falls behind the start of
//! the track and never lies behind its end.
//!
//! The shift is stored as a manual beatgrid override: it survives a
//! restart and wins over the detected grid (BPM-003).

use std::path::Path;

use phairdj_library::Library;

use super::{deck_label, DjState};

/// The step of one nudge of the beatgrid, in milliseconds.
///
/// The nudge moves the beatgrid of a deck a little to the left or to
/// the right: it is the fine correction of a grid that is a little off.
pub const BEATGRID_NUDGE_MS: f32 = 10.0;

/// Shift the beatgrid of a deck by a number of milliseconds.
///
/// A positive delta moves the grid later, a negative delta moves it
/// earlier.  The shift is stored as a manual beatgrid override, so it
/// survives a restart (BPM-003).
pub(super) fn nudge_beatgrid(state: &mut DjState, deck: usize, delta_ms: f32) {
    let deck_number = deck as u32;

    let (first_beat, sample_rate, total_frames, track_id, bpm) = match state.deck_at(deck) {
        Some(slot) => (
            slot.first_beat_frame,
            slot.sample_rate,
            slot.total_frames,
            slot.track_id,
            slot.bpm,
        ),
        None => return,
    };

    let Some(first_beat) = first_beat else {
        state.notice = Some(format!(
            "The beatgrid of deck {} is not known.",
            deck_label(deck_number)
        ));
        return;
    };

    let engine_rate = state.sample_rate();

    // The grid refers to the sample rate of the file; without a known
    // rate the rate of the engine is the best guess available.
    let grid_rate = if sample_rate > 0 {
        sample_rate
    } else {
        engine_rate
    };

    if grid_rate == 0 {
        state.notice = Some(format!(
            "The beatgrid of deck {} has no sample rate.",
            deck_label(deck_number)
        ));
        return;
    }

    let delta_frames = (delta_ms / 1000.0 * grid_rate as f32).round() as i64;
    let target = (first_beat as i64 + delta_frames).max(0) as u64;

    // The first beat may not lie behind the end of the track.  The
    // length of the track is counted in the frames of the engine, so it
    // is counted in the frames of the grid before it is compared.
    let end = if engine_rate > 0 && total_frames > 0 {
        total_frames as u128 * grid_rate as u128 / engine_rate as u128
    } else {
        0
    };

    let target = if end > 0 {
        target.min(end.saturating_sub(1) as u64)
    } else {
        target
    };

    // The shift is stored as a manual override: it wins over the
    // detected grid and survives a restart (BPM-003).  A deck without a
    // known tempo has no grid to store.
    if bpm > 0.0 {
        if let (Some(track_id), Some(library_path)) =
            (track_id, state.library_path().map(Path::to_path_buf))
        {
            let stored = Library::open(&library_path).and_then(|library| {
                library.set_manual_beatgrid_override(track_id, bpm, target, grid_rate)
            });

            if let Err(error) = stored {
                state.errors.push(format!(
                    "The manual beatgrid of deck {} could not be stored ({error}).",
                    deck_label(deck_number)
                ));
            }
        }
    }

    if let Some(slot) = state.deck_mut(deck_number) {
        slot.first_beat_frame = Some(target);
    }

    // The deck reads the engine again, so the playhead and the levels
    // of the deck are the ones of the moment.
    state.refresh();

    state.notice = Some(format!(
        "The beatgrid of deck {} moved {:+.0} ms.",
        deck_label(deck_number),
        delta_ms
    ));
}
