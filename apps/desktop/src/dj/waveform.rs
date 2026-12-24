// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/waveform.rs — the waveform of a deck.
//!
//! The waveform of a track is computed once, when the track is loaded,
//! and kept in the deck.  The computation decodes the whole file, so it
//! runs on a worker thread: the thread that draws the window never
//! waits for it.

use super::*;

/// Compute the waveform of a deck in a worker thread.
///
/// The analysis decodes the whole file, so it must not run on the
/// thread that draws the window.
pub(super) fn waveform_task(engine: Arc<Engine>, deck: u32) -> Task<DjMessage> {
    Task::perform(
        async move {
            let (sender, receiver) = iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let peaks = engine.compute_waveform(deck, WAVEFORM_BINS).ok();
                let _ = sender.send(peaks);
            });
            receiver.await.ok().flatten()
        },
        move |peaks| DjMessage::WaveformReady { deck, peaks },
    )
}
