// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/stems_model.rs — the separation model of the studio.
//!
//! The weights of the separation model are not shipped with the
//! application: they are about 290 MB and are fetched from the mirror
//! of the upstream project.  Two rules hold here:
//!
//!   * the download only starts when the user asks for it in the
//!     settings (SEC-002, STEM-002 criterion 4).  A separation never
//!     fetches the weights; it stops with a message that names the
//!     reason.
//!   * the file is only used when its SHA-256 digest matches the digest
//!     that upstream records (STEM-003).
//!
//! The progress of the download travels over the subscription channel of
//! the window, the same way the events of the MIDI controller do.

use std::path::{Path, PathBuf};

use iced::futures::channel::mpsc::UnboundedSender;
use iced::Task;

use crate::app::{AppState, Message};

/// The events of the download of the model.
#[derive(Debug, Clone)]
pub enum StemsModelUpdate {
    /// The share of the file that has arrived, from zero to one.
    Progress(f32),
}

/// What the settings panel shows about the model.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelState {
    /// The path of the model file of the user.
    pub path: Option<PathBuf>,
    /// True when the file is on the disk and matches its digest.
    pub installed: bool,
    /// True while the download runs.
    pub downloading: bool,
    /// The share of the file that has arrived.
    pub progress: f32,
    /// The message of the last action about the model.
    pub notice: Option<String>,
}

/// The path of the model file of the user.
///
/// The path is the one of the application-support area; it is the same
/// path the separation uses.
pub fn model_path() -> Option<PathBuf> {
    phairdj_stems::paths::model_path().ok()
}

/// True when the model is on the disk and matches its digest.
///
/// A file that is there but damaged is not installed: it cannot be
/// used for a separation.
pub fn model_is_verified(path: &Path) -> bool {
    phairdj_stems::model_integrity::model_is_verified(path)
}

/// The state of the model, as the settings panel shows it.
pub fn model_state(state: &AppState) -> ModelState {
    let path = model_path();
    let installed = path.as_deref().map(model_is_verified).unwrap_or(false);

    ModelState {
        path,
        installed,
        downloading: state.stems_model_downloading,
        progress: state.stems_model_progress,
        notice: state.stems_model_notice.clone(),
    }
}

/// Start the download of the separation model.
///
/// The function is called by the button of the settings panel: the
/// download of about 290 MB is an explicit action of the user and
/// never a side effect of a separation.
pub fn start_download(state: &AppState) -> Task<Message> {
    let Some(path) = model_path() else {
        return Task::none();
    };

    let sender = state.stems_model_sender.clone();

    Task::perform(
        async move {
            let outcome =
                phairdj_stems::model_download::download_model_to(&path, move |progress| {
                    if let Some(sender) = sender.as_ref() {
                        let _ = sender.unbounded_send(StemsModelUpdate::Progress(progress));
                    }
                })
                .await;

            outcome
                .map(|()| path.display().to_string())
                .map_err(|error| error.to_string())
        },
        Message::StemsModelDownloadFinished,
    )
}

// ---------------------------------------------------------------------------
// The subscription
// ---------------------------------------------------------------------------

/// The subscription that brings the progress of the download into the window.
///
/// The channel of the progress is built here, inside the stream: the
/// sender of the channel is handed to the window as a message, so that
/// the download can push its progress into it.
pub fn subscription() -> iced::Subscription<Message> {
    iced::Subscription::run(event_stream)
}

/// The stream of the progress of the download.
fn event_stream() -> iced::futures::stream::BoxStream<'static, Message> {
    use iced::futures::StreamExt;

    let (sender, receiver) = iced::futures::channel::mpsc::unbounded::<StemsModelUpdate>();
    let ready = iced::futures::stream::once(async move { Message::StemsModelChannelReady(sender) });
    let events = receiver.map(Message::StemsModelUpdate);

    iced::futures::stream::select(ready, events).boxed()
}

/// Remember the sender of the progress channel.
pub fn attach_sender(state: &mut AppState, sender: UnboundedSender<StemsModelUpdate>) {
    state.stems_model_sender = Some(sender);
}
