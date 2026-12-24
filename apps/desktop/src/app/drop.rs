// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/drop.rs — what the window does with a file the user drops on it.
//!
//! A dropped file is loaded onto a deck of the studio:
//!
//!   * a file whose extension the studio cannot decode is reported and
//!     left alone;
//!   * the deck that takes the file is chosen by the state of the
//!     studio: deck A takes the file as long as it is not playing, deck
//!     B takes it when deck A plays and deck B is idle.
//!
//! A file that is dragged over the window is not loaded yet: the studio
//! only says which deck would take it, so the interface can mark that
//! deck as the target of the drop.
//!
//! The status of the studio reports what happened, so the DJ sees the
//! file and the deck it went to.

use std::path::PathBuf;

use iced::Task;

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, LoadedTrack, LoudnessMeasurement};
use crate::drop;

/// The deck that takes a file that is dropped onto the window.
///
/// The choice is the one of the drop: deck A takes the file as long as
/// it is not playing, deck B takes it when deck A plays and deck B is
/// idle.
fn target_deck(state: &AppState) -> u32 {
    drop::deck_for_drop(
        state.dj.deck(crate::dj::DECK_A).playing,
        state.dj.deck(crate::dj::DECK_B).playing,
    )
}

/// Answer a file that was dropped onto the window.
pub fn handle_drop(state: &mut AppState, path: PathBuf) -> Task<Message> {
    // The file has landed: the target of the drop is gone.
    state.drop_hover_deck = None;

    if !drop::is_audio_file(&path) {
        let notice = drop::rejected_notice(&path);
        state.last_error = Some(notice.clone());
        state.dj.set_notice(notice);
        return Task::none();
    }

    let deck = target_deck(state);

    let track = LoadedTrack {
        path: path.clone(),
        title: drop::title_of(&path),
        artist: String::new(),
        bpm: None,
        key: None,
        track_id: None,
        content_hash: None,
        loudness: LoudnessMeasurement::none(),
    };

    state.dj.set_notice(drop::dropped_notice(&path, deck));

    crate::dj::update(&mut state.dj, DjMessage::LoadTrack { deck, track }).map(Message::Dj)
}

/// Answer a file that is dragged over the window.
///
/// The window marks the deck that would take the file.  A file the
/// studio cannot decode marks no deck: there is nothing to drop there.
pub fn handle_file_hovered(state: &mut AppState, path: PathBuf) -> Task<Message> {
    state.drop_hover_deck = if drop::is_audio_file(&path) {
        Some(target_deck(state) as usize)
    } else {
        None
    };

    Task::none()
}

/// Answer the files that left the window.
///
/// The target of the drop is gone with them: no deck is marked any
/// more.
pub fn handle_files_hovered_left(state: &mut AppState) -> Task<Message> {
    state.drop_hover_deck = None;

    Task::none()
}
