// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/waveform.rs — the waveform of a deck.
//!
//! Measuring the waveform of a track means decoding the whole file, so
//! the studio never does it on the thread that draws the window: the
//! extraction runs on a worker thread and its result arrives later as
//! `DjMessage::WaveformReady`.
//!
//! A deck can be loaded again while an extraction is still running.
//! Every extraction therefore carries the request it belongs to — the
//! deck, the track, the file and the number of the load — and a result
//! that does not belong to the deck any more is dropped: the waveform
//! of a track that was replaced never reaches the interface and never
//! reaches the library.
//!
//! The worker measures the file the request names, not the file that is on
//! the deck.  The engine therefore never reads the state of the deck while
//! the extraction runs: a deck that is loaded again in the meantime cannot
//! change what the worker measures.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use iced::Task;
use phairdj_audio::{Engine, WaveformPeaks};
use phairdj_core::TrackId;

use super::background_messages::BackgroundMessage;
use super::{deck_label, DjMessage, DjState, LoadedTrack, WAVEFORM_BINS};

/// The extraction of a waveform that a deck waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveformRequest {
    /// The deck the track is on.
    pub deck: u32,
    /// The track, when the library knows it.
    pub track_id: Option<TrackId>,
    /// The file the waveform is measured from.
    pub path: PathBuf,
    /// The number of the load of the deck.
    ///
    /// The number grows with every load, so a track that is loaded
    /// twice on the same deck is told apart by the number and not only
    /// by the file.
    pub generation: u64,
}

/// The cell that holds the extraction a deck waits for.
///
/// The cell is shared with the worker thread: the worker reads it
/// before it decodes the file, so a deck that holds another track in
/// the meantime is not decoded a second time.
pub(super) type WaveformCell = Arc<Mutex<Option<WaveformRequest>>>;

/// Build the cell of a deck that waits for no extraction.
pub(super) fn new_cell() -> WaveformCell {
    Arc::new(Mutex::new(None))
}

/// Start the extraction of the waveform of a track.
///
/// The request is written into the cell of the deck and the number of
/// the load grows, so the extraction of the track that was on the deck
/// before is dropped when its result arrives.
pub(super) fn begin_extraction(
    state: &mut DjState,
    deck: u32,
    track: &LoadedTrack,
) -> WaveformRequest {
    let generation = match state.deck_mut(deck) {
        Some(slot) => {
            slot.load_generation += 1;
            slot.load_generation
        }
        None => 0,
    };

    let request = WaveformRequest {
        deck,
        track_id: track.track_id,
        path: track.path.clone(),
        generation,
    };

    if let Some(cell) = state.waveform_cell(deck) {
        let mut waiting = cell.lock().unwrap_or_else(|error| error.into_inner());
        *waiting = Some(request.clone());
    }

    request
}

/// Measure the waveform of a track in a worker thread.
///
/// The decoding of the file is the slow part of the extraction, so it
/// runs on its own thread and not on the thread that draws the window.
pub(super) fn waveform_task(
    engine: Arc<Engine>,
    request: WaveformRequest,
    cell: WaveformCell,
) -> Task<DjMessage> {
    let answered = request.clone();

    Task::perform(
        async move {
            let (sender, receiver) = iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let peaks = measure(&engine, &request, &cell);
                let _ = sender.send(peaks);
            });
            receiver.await.ok().flatten()
        },
        move |peaks| {
            DjMessage::Background(BackgroundMessage::WaveformReady {
                request: answered.clone(),
                peaks,
            })
        },
    )
}

/// Measure the waveform, unless the deck holds another track by now.
///
/// The engine measures the file the request names, so a deck that was
/// loaded again in the meantime does not change the result: the worker
/// never reads the state of the deck.
pub(super) fn measure(
    engine: &Engine,
    request: &WaveformRequest,
    cell: &WaveformCell,
) -> Option<WaveformPeaks> {
    if !cell_holds(cell, request) {
        return None;
    }

    engine
        .compute_waveform_file(&request.path, WAVEFORM_BINS)
        .ok()
        .map(|waveform| waveform.peaks)
}

/// True when the cell still holds the request of the extraction.
///
/// The cell is the answer of the deck: it holds the request of the
/// track that is on the deck.
fn cell_holds(cell: &WaveformCell, request: &WaveformRequest) -> bool {
    let waiting = cell.lock().unwrap_or_else(|error| error.into_inner());
    waiting.as_ref() == Some(request)
}

/// Fill a deck with a waveform that was measured in the background.
///
/// The result belongs to the track it was measured for: when the deck
/// holds another track by now, the result is dropped and the deck keeps
/// the waveform of the track that is on it.
///
/// The waveform is half of the measurement of the phrases (BPM-004), so
/// the phrases are measured again and written into the library.  The
/// waveform itself is written into the library as well (schema version
/// 8), so the next load of the track shows the shape of its material at
/// once.
pub(super) fn apply_waveform(
    state: &mut DjState,
    request: WaveformRequest,
    peaks: Option<WaveformPeaks>,
) {
    if !deck_holds(state, &request) {
        return;
    }

    let Some(peaks) = peaks else {
        state.errors.push(format!(
            "Deck {}: the waveform of the track could not be measured.",
            deck_label(request.deck)
        ));
        return;
    };

    if let Some(slot) = state.deck_mut(request.deck) {
        slot.peaks = Some(peaks);
    }

    super::phrases::refresh_phrases(state, request.deck);
    super::waveform_store::persist_waveform(state, request.deck);
}

/// True when the deck still holds the track of the request.
///
/// The number of the load tells a track that was loaded twice apart from
/// a track that was loaded once.
fn deck_holds(state: &DjState, request: &WaveformRequest) -> bool {
    let Some(deck) = state.deck_at(request.deck as usize) else {
        return false;
    };

    deck.load_generation == request.generation
        && deck.path.as_deref() == Some(request.path.as_path())
        && deck.track_id == request.track_id
}
