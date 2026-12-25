// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/preview.rs — the audition of a track of the library.
//!
//! The preview plays a track on the cue bus of the engine, so that the
//! DJ hears it in the headphones without loading it onto a deck.  The
//! house output stays silent: the preview belongs to the cue bus alone.
//!
//! The rules of the preview:
//!
//!   * the button of the track that is previewed stops the preview;
//!   * a track that is loaded onto a deck stops the preview: the
//!     headphones belong to the deck now;
//!   * a preview that ends by itself clears the state of the studio, so
//!     that the button of the track does not keep its accent;
//!   * a studio without an engine says so instead of pretending that a
//!     preview runs.

use std::path::{Path, PathBuf};

use phairdj_core::TrackId;

use super::{DjState, EngineCommand};

impl DjState {
    /// The track that is previewed, when a preview runs.
    ///
    /// `None` when nothing is previewed: the studio does not guess, it
    /// knows what the engine told it.
    pub fn previewing_track(&self) -> Option<TrackId> {
        self.previewing_track
    }

    /// True while the studio holds a preview.
    #[allow(dead_code)]
    pub fn is_previewing(&self) -> bool {
        self.previewing_track.is_some()
    }

    /// The truth of the engine about the preview.
    ///
    /// The engine owns the preview: the studio asks it, so that the
    /// interface never shows a preview that does not run.
    #[allow(dead_code)]
    pub fn engine_is_previewing(&self) -> bool {
        self.engine
            .as_ref()
            .map(|engine| engine.is_previewing())
            .unwrap_or(false)
    }

    /// The label of the button of a track.
    ///
    /// The button of the track that is previewed stops the preview; the
    /// button of every other track starts it.
    pub fn preview_button_label(&self, track_id: TrackId) -> &'static str {
        if self.previewing_track == Some(track_id) {
            "STOP"
        } else {
            "PREVIEW"
        }
    }

    /// Start the preview of a track, or stop it when the track is the
    /// one that is previewed already.
    ///
    /// The button of the track that runs stops the preview; that is the
    /// only way to stop it, besides loading a track onto a deck.
    pub fn toggle_preview(&mut self, track_id: TrackId, path: PathBuf) {
        if self.previewing_track == Some(track_id) {
            self.stop_preview();
            return;
        }

        self.start_preview(track_id, path);
    }

    /// Start the preview of a track on the cue bus.
    ///
    /// The engine decodes the beginning of the file while it starts the
    /// preview.  The call blocks the thread it runs on, so it belongs to
    /// the thread of the interface and never to the audio callback.
    pub fn start_preview(&mut self, track_id: TrackId, path: PathBuf) {
        let Some(engine) = self.engine.clone() else {
            self.notice = Some("The audio engine is not running; there is no preview.".to_string());
            return;
        };

        // The engine holds one preview at a time: a new one replaces the
        // running one.
        if self.previewing_track.is_some() {
            engine.stop_preview();
            self.dispatched.push(EngineCommand::StopPreview);
        }

        self.dispatched
            .push(EngineCommand::StartPreview { path: path.clone() });

        match engine.start_preview(&path) {
            Ok(()) => {
                self.previewing_track = Some(track_id);
                self.notice = Some(preview_notice(&path));
            }
            Err(error) => {
                // A preview that could not be started is not running: the
                // studio says why and shows no accent.
                self.previewing_track = None;
                self.errors
                    .push(format!("The preview of {} failed: {error}", path.display()));
                self.notice = None;
            }
        }
    }

    /// Stop the preview; the cue bus falls silent at once.
    ///
    /// A studio that holds no preview does nothing: the engine is not
    /// asked and the trace of the session stays clean.
    pub fn stop_preview(&mut self) {
        if self.previewing_track.is_none() {
            return;
        }

        if let Some(engine) = self.engine.as_ref() {
            engine.stop_preview();
        }

        self.dispatched.push(EngineCommand::StopPreview);
        self.previewing_track = None;
    }
}

/// The message that tells the user that a preview runs.
///
/// The message names the file, not the track: the studio knows the file
/// of the preview, the title of the track belongs to the library.
fn preview_notice(path: &Path) -> String {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("the track");

    format!("{name} is previewed on the cue bus.")
}
