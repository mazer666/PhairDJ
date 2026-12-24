// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/waveform_store.rs — the waveform of a track in the library.
//!
//! Computing the waveform of a track means decoding the whole file, so
//! the studio keeps the result in the library and reads it again the
//! next time the track is loaded (schema version 8).  A track that is
//! loaded a second time therefore shows its waveform at once instead of
//! after another round of decoding.
//!
//! The cache belongs to the file, not to the row of the track: it
//! carries the hash of the content it was computed from.  A file that
//! changed invalidates the cache on its own — the studio simply asks
//! for the waveform of the hash it has and gets nothing back when the
//! cached one belongs to another version of the file.

use std::path::Path;

use phairdj_audio::WaveformPeaks;
use phairdj_library::Library;

use super::{DjState, LoadedTrack, WAVEFORM_BINS};

// ---------------------------------------------------------------------------
// Reading the cache
// ---------------------------------------------------------------------------

/// Fill a deck with the waveform the library already holds.
///
/// The waveform is read when a track is loaded onto a deck: the deck
/// shows the shape of its material at once, without waiting for the
/// extraction that decodes the file.
///
/// A track the library does not know, a studio without a library, or a
/// cache that belongs to another version of the file: the deck waits
/// for its own extraction.
///
/// The function answers whether the cache was used.  A cache that was
/// measured in another resolution or in another sample rate is not the
/// waveform the studio would draw, so it is refused as well: the file
/// is decoded again and the cache is written anew.
pub(super) fn rehydrate_waveform(state: &mut DjState, deck: u32, track: &LoadedTrack) -> bool {
    let Some(track_id) = track.track_id else {
        return false;
    };
    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return false;
    };
    let Some(content_hash) = track.content_hash.as_deref() else {
        // Without the hash of the file the cache cannot be trusted: the
        // studio waits for its own extraction.
        return false;
    };

    let stored = match Library::open(&library_path)
        .and_then(|library| library.waveform_peaks_for_track(track_id, content_hash))
    {
        Ok(stored) => stored,
        Err(error) => {
            state
                .errors
                .push(format!("The waveform could not be read ({error})."));
            return false;
        }
    };

    let Some((peaks, sample_rate)) = stored else {
        return false;
    };

    if sample_rate != state.sample_rate() {
        // The engine runs in another sample rate than the cache was
        // measured in: the waveform of the studio would be another one.
        return false;
    }

    let Some(peaks) = peaks_of(&peaks) else {
        // A waveform that cannot be read is not drawn: a wrong shape is
        // worse than no shape at all.
        return false;
    };

    if peaks.peaks_min.len() != WAVEFORM_BINS as usize {
        // The cache was measured with another resolution; the studio
        // draws the waveform of its own resolution.
        return false;
    }

    if let Some(slot) = state.deck_mut(deck) {
        slot.peaks = Some(peaks);
    }

    true
}

// ---------------------------------------------------------------------------
// Writing the cache
// ---------------------------------------------------------------------------

/// Store the waveform of a deck in the library.
///
/// The waveform is stored when the extraction of the track is done, so
/// that the next time the track is loaded the shape of its material is
/// there at once.
///
/// A deck without a track of the library has nothing to store, and a
/// studio without a library keeps its waveform for itself.
pub(super) fn persist_waveform(state: &mut DjState, deck: u32) {
    let Some(track_id) = state.deck(deck).track_id else {
        return;
    };
    let Some(library_path) = state.library_path().map(Path::to_path_buf) else {
        return;
    };
    let Some(content_hash) = state.deck(deck).content_hash.clone() else {
        return;
    };
    let Some(peaks) = state.deck(deck).peaks.clone() else {
        return;
    };

    let flat = flatten(&peaks);
    let sample_rate = state.sample_rate();

    let stored = Library::open(&library_path).and_then(|library| {
        library.set_waveform_peaks(track_id, &content_hash, &flat, sample_rate)
    });

    if let Err(error) = stored {
        state.errors.push(format!(
            "The waveform of the track could not be stored ({error})."
        ));
    }
}

// ---------------------------------------------------------------------------
// The two forms of a waveform
// ---------------------------------------------------------------------------

/// The peaks of a deck as the flat list the library stores.
///
/// The pairs keep the two envelopes of the waveform together: the lower
/// and the upper bound of one bin, one after the other.
fn flatten(peaks: &WaveformPeaks) -> Vec<f32> {
    let bins = peaks.peaks_min.len().min(peaks.peaks_max.len());
    let mut flat = Vec::with_capacity(bins * 2);

    for bin in 0..bins {
        flat.push(peaks.peaks_min[bin]);
        flat.push(peaks.peaks_max[bin]);
    }

    flat
}

/// The waveform of a stored list of peaks.
///
/// The list comes in pairs; a list that does not is refused, so that a
/// broken cache never reaches the window.
fn peaks_of(flat: &[f32]) -> Option<WaveformPeaks> {
    if flat.len() % 2 != 0 {
        return None;
    }

    let bins = flat.len() / 2;
    let mut peaks_min = Vec::with_capacity(bins);
    let mut peaks_max = Vec::with_capacity(bins);

    for pair in flat.chunks_exact(2) {
        peaks_min.push(pair[0]);
        peaks_max.push(pair[1]);
    }

    Some(WaveformPeaks {
        peaks_min,
        peaks_max,
    })
}
