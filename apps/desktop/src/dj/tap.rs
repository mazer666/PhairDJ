// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/tap.rs — the tap tempo of a deck.
//!
//! Some tracks have no usable beatgrid: the detector guesses a tempo that
//! is 20 BPM off, and the DJ has no way to correct it.  The tap tempo is
//! the way out: the user taps the beat of the track and the studio reads
//! the tempo out of the gaps between the taps.
//!
//! Three rules hold throughout:
//!
//!   * the studio keeps the last six taps; older taps fall out of the
//!     list, so a long tap sequence keeps the tempo of the moment;
//!   * a gap of more than 2.5 seconds means the user stopped tapping:
//!     the list starts again, because the tempo of the next tap has
//!     nothing to do with the taps before the pause;
//!   * the tempo that comes out of the taps is limited to the range a
//!     track can plausibly have (40 … 220 BPM), so a double tap never
//!     sets a tempo of the interface that no record has.
//!
//! The tempo of a tap is stored as a manual beatgrid override, exactly
//! like the tempo of the half and double buttons: it survives a restart
//! and wins over the detected tempo (BPM-003).

use std::sync::OnceLock;
use std::time::Instant;

use phairdj_library::Library;

use super::{deck_label, DjState};

/// The number of taps the studio keeps.
///
/// The list of the taps is short on purpose: the tempo is read from the
/// gaps between the taps, and a long series of taps would drag the
/// tempo towards the past.
pub const TAP_MAX_TAPS: usize = 6;

/// The gap between two taps that ends a tap sequence, in milliseconds.
///
/// A pause of the user means a new beginning: the taps before the pause
/// say nothing about the tempo of the taps after it.
pub const TAP_RESET_GAP_MS: u64 = 2_500;

/// The slowest tempo a tap can set, in BPM.
pub const TAP_MIN_BPM: f32 = 40.0;

/// The fastest tempo a tap can set, in BPM.
pub const TAP_MAX_BPM: f32 = 220.0;

/// The clock of the studio, in milliseconds.
///
/// The clock is monotonic: the system clock can jump, and a jump would
/// make the gaps between the taps meaningless.
fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();

    let start = START.get_or_init(Instant::now);
    start.elapsed().as_millis() as u64
}

/// The tempo the taps of the user stand for.
///
/// The function is pure: it reads the moments of the taps and returns
/// the tempo they mean.  `None` means that the taps are not enough to
/// tell a tempo: one tap is only a moment, not a beat.
pub(super) fn tempo_from_taps(taps: &[u64]) -> Option<f32> {
    if taps.len() < 2 {
        return None;
    }

    let first = taps[0];
    let last = taps[taps.len() - 1];

    // The mean gap between the taps: the span from the first to the
    // last tap, divided by the number of gaps in between.
    let span = last.checked_sub(first)?;
    let gaps = (taps.len() - 1) as u64;
    let mean_gap_ms = span as f64 / gaps as f64;

    if mean_gap_ms <= 0.0 {
        // Two taps at the same moment: the tempo is the fastest one the
        // studio accepts.
        return Some(TAP_MAX_BPM);
    }

    let bpm = 60_000.0 / mean_gap_ms;
    Some(bpm.clamp(TAP_MIN_BPM as f64, TAP_MAX_BPM as f64) as f32)
}

/// Write a tap into the list of the taps of a deck.
///
/// The function returns the tempo the taps mean, when they mean one.
/// A gap of more than [`TAP_RESET_GAP_MS`] starts a new sequence.
fn record_tap(taps: &mut Vec<u64>, now_ms: u64) -> Option<f32> {
    if let Some(&last) = taps.last() {
        if now_ms.saturating_sub(last) > TAP_RESET_GAP_MS {
            // The user stopped tapping: the taps before the pause say
            // nothing about the tempo of the next tap.
            taps.clear();
        }
    }

    taps.push(now_ms);

    // Only the taps of the moment are kept.
    if taps.len() > TAP_MAX_TAPS {
        let excess = taps.len() - TAP_MAX_TAPS;
        taps.drain(0..excess);
    }

    tempo_from_taps(taps)
}

/// Tap the tempo of a deck.
pub(super) fn tap_bpm(state: &mut DjState, deck: usize) {
    tap_bpm_at(state, deck, now_ms());
}

/// Tap the tempo of a deck at a given moment.
///
/// The moment is a parameter so that the tests can tap without waiting:
/// the function itself never asks the clock.
pub(super) fn tap_bpm_at(state: &mut DjState, deck: usize, now_ms: u64) {
    let deck_number = deck as u32;

    let bpm = {
        let Some(slot) = state.deck_mut(deck_number) else {
            return;
        };

        record_tap(&mut slot.tap_timestamps_ms, now_ms)
    };

    let Some(bpm) = bpm else {
        state.notice = Some(format!(
            "Deck {} waits for the second tap.",
            deck_label(deck_number)
        ));
        return;
    };

    let (track_id, first_beat_frame, sample_rate) = match state.deck_at(deck) {
        Some(slot) => (
            slot.track_id,
            slot.first_beat_frame.unwrap_or(0),
            slot.sample_rate,
        ),
        None => return,
    };

    // The grid refers to the sample rate of the file; without a known
    // rate the rate of the engine is the best guess available.
    let grid_rate = if sample_rate > 0 {
        sample_rate
    } else {
        state.sample_rate()
    };

    // The tempo of the taps is a manual override: it survives a restart
    // and wins over the detected tempo (BPM-003).
    if let (Some(track_id), Some(library_path)) = (
        track_id,
        state.library_path().map(std::path::Path::to_path_buf),
    ) {
        let stored = Library::open(&library_path).and_then(|library| {
            library.set_manual_beatgrid_override(track_id, bpm, first_beat_frame, grid_rate)
        });

        if let Err(error) = stored {
            state.errors.push(format!(
                "The manual tempo of deck {} could not be stored ({error}).",
                deck_label(deck_number)
            ));
        }
    }

    if let Some(slot) = state.deck_mut(deck_number) {
        slot.bpm = bpm;
    }

    // A new tempo changes the delay of the echo of the deck.
    state.resync_echo_delay(deck_number);

    // A deck that is locked onto this one follows the new tempo.
    state.refresh_sync_locks();

    state.notice = Some(format!(
        "The tempo of deck {} is now {:.1} BPM.",
        deck_label(deck_number),
        bpm
    ));
}
