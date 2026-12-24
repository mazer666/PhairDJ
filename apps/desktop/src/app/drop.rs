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
//! The status of the studio reports what happened, so the DJ sees the
//! file and the deck it went to.

use std::path::PathBuf;

use iced::Task;

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, LoadedTrack};
use crate::drop;

/// Answer a file that was dropped onto the window.
pub fn handle_drop(state: &mut AppState, path: PathBuf) -> Task<Message> {
    if !drop::is_audio_file(&path) {
        let notice = drop::rejected_notice(&path);
        state.last_error = Some(notice.clone());
        state.dj.set_notice(notice);
        return Task::none();
    }

    let deck = drop::deck_for_drop(
        state.dj.deck(crate::dj::DECK_A).playing,
        state.dj.deck(crate::dj::DECK_B).playing,
    );

    let track = LoadedTrack {
        path: path.clone(),
        title: drop::title_of(&path),
        artist: String::new(),
        bpm: None,
        key: None,
        track_id: None,
        content_hash: None,
    };

    state.dj.set_notice(drop::dropped_notice(&path, deck));

    crate::dj::update(&mut state.dj, DjMessage::LoadTrack { deck, track }).map(Message::Dj)
}
