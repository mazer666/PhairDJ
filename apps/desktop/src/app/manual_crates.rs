// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/manual_crates.rs — the manual crates of the window.
//!
//! A manual crate is a named collection of tracks that the user fills by
//! hand.  The crates live in the library; the window reads them, writes
//! them and asks the library for the members of the chosen crate.
//!
//! Three rules of the window are worth naming:
//!
//!   * a crate of the user is never invented by the shell: the list is
//!     read from the database, so a crate the user deleted does not come
//!     back;
//!   * the tracks of a crate belong to the user: the window only adds
//!     and removes memberships, it never touches the track itself;
//!   * a track that is added to a crate without a crate being chosen goes
//!     into the only crate of the library, if there is exactly one.

use iced::Task;
use phairdj_core::TrackId;
use phairdj_library::ManualCrate;

use super::{AppState, Message};

/// The message that names a crate which does not exist.
const NO_CRATE: &str = "Create a crate before you add a track to it.";

// ---------------------------------------------------------------------------
// The actions
// ---------------------------------------------------------------------------

/// Create a manual crate with the name the user typed.
///
/// The crate is written by the library; the window reads the crates
/// again afterwards, so the chip of the new crate appears with the name
/// it has in the database.
pub fn create(state: &mut AppState) -> Task<Message> {
    let name = state.manual_crate_name_input.trim().to_string();
    if name.is_empty() {
        state.last_error = Some("A crate needs a name.".to_string());
        return Task::none();
    }

    let path = state.library_path.clone();

    Task::perform(
        async move { crate::app::io::create_manual_crate(&path, &name) },
        Message::ManualCrateCreated,
    )
}

/// Delete a manual crate.
///
/// The tracks of the user are never touched by this: only the crate and
/// its membership go.
pub fn delete(state: &mut AppState, id: i64) -> Task<Message> {
    let path = state.library_path.clone();

    Task::perform(
        async move { crate::app::io::delete_manual_crate(&path, id) },
        Message::ManualCratesLoaded,
    )
}

/// Choose a manual crate, or every track when the crate is `None`.
///
/// The members of the crate are read from the library; the list of the
/// window is filtered by them afterwards.
///
/// The answer carries the task that scrolls the list: a crate that
/// moved the selection of the DJ brings its row onto the screen.
pub fn select(state: &mut AppState, id: Option<i64>) -> Task<Message> {
    state.selected_manual_crate = id;

    match id {
        Some(crate_id) => {
            let path = state.library_path.clone();
            // The membership of a crate that was read already is used
            // right away; the library confirms it in the background.
            let scrolled = state.recompute_visible().unwrap_or_else(Task::none);

            Task::batch([
                scrolled,
                Task::perform(
                    async move {
                        crate::app::io::load_manual_crate_members(&path, crate_id)
                            .map(|members| (crate_id, members))
                    },
                    Message::ManualCrateMembersLoaded,
                ),
            ])
        }
        None => state.recompute_visible().unwrap_or_else(Task::none),
    }
}

/// Add a track to the chosen crate.
///
/// The crate of the target is the crate the user has chosen; if there is
/// none and the library holds exactly one crate, that one is the
/// target.  Without any crate the action is refused with an answer,
/// never with a silent nothing.
pub fn add_track(state: &mut AppState, track_id: TrackId) -> Task<Message> {
    let Some(crate_id) = target_crate(state) else {
        state.last_error = Some(NO_CRATE.to_string());
        return Task::none();
    };

    state.selected_manual_crate = Some(crate_id);
    let path = state.library_path.clone();

    Task::perform(
        async move {
            crate::app::io::add_track_to_manual_crate(&path, crate_id, track_id)
                .map(|members| (crate_id, members))
        },
        Message::ManualCrateMembersLoaded,
    )
}

/// Add a track to the crate it was dropped onto.
///
/// The drop names the crate: the track goes into the crate under the
/// mouse, not into the crate the list is filtered by.  The write goes
/// through the same pipeline as the button of the row, so that a crate
/// holds a track exactly once.
pub fn add_track_to_crate(state: &mut AppState, crate_id: i64, track_id: TrackId) -> Task<Message> {
    // The crate the track landed in is the crate the list is filtered by
    // from now on: the DJ sees what he just filled.
    state.selected_manual_crate = Some(crate_id);
    let path = state.library_path.clone();

    Task::perform(
        async move {
            crate::app::io::add_track_to_manual_crate(&path, crate_id, track_id)
                .map(|members| (crate_id, members))
        },
        Message::ManualCrateMembersLoaded,
    )
}

/// Remove a track from the chosen crate.
///
/// Only the crate the user is in can lose a track; without a chosen
/// crate there is nothing to remove the track from.
pub fn remove_track(state: &mut AppState, track_id: TrackId) -> Task<Message> {
    let Some(crate_id) = state.selected_manual_crate else {
        state.last_error = Some("Choose a crate before you remove a track.".to_string());
        return Task::none();
    };

    let path = state.library_path.clone();

    Task::perform(
        async move {
            crate::app::io::remove_track_from_manual_crate(&path, crate_id, track_id)
                .map(|members| (crate_id, members))
        },
        Message::ManualCrateMembersLoaded,
    )
}

// ---------------------------------------------------------------------------
// The answers
// ---------------------------------------------------------------------------

/// Take over the crates that were read from the library.
///
/// A crate that was deleted is forgotten: the selection falls back to
/// every track and its membership leaves the window with it.
///
/// The answer carries the task that scrolls the list: the list of the
/// DJ can change while the crates are read.
pub fn take_crates(state: &mut AppState, crates: Vec<ManualCrate>) -> Task<Message> {
    state.manual_crates = crates;

    let known: Vec<i64> = state.manual_crates.iter().map(|value| value.id).collect();
    state
        .manual_crate_members
        .retain(|crate_id, _| known.contains(crate_id));

    if let Some(selected) = state.selected_manual_crate {
        if !state.manual_crates.iter().any(|value| value.id == selected) {
            state.selected_manual_crate = None;
        }
    }

    state.last_error = None;
    state.recompute_visible().unwrap_or_else(Task::none)
}

/// Take over the crates that were read after a crate was written.
///
/// The field of the name is cleared: the crate exists now and the name
/// would be taken by the next crate the user writes.
pub fn take_created_crates(state: &mut AppState, crates: Vec<ManualCrate>) -> Task<Message> {
    let task = take_crates(state, crates);
    state.manual_crate_name_input.clear();
    task
}

/// Take over the members of the chosen crate.
///
/// The members are the tracks of the user; the window only uses their
/// numbers to filter the list.
///
/// The answer carries the task that scrolls the list: the members that
/// arrived can move the selection of the DJ.
pub fn take_members(state: &mut AppState, crate_id: i64, members: Vec<TrackId>) -> Task<Message> {
    state
        .manual_crate_members
        .insert(crate_id, members.into_iter().collect());
    state.last_error = None;
    state.recompute_visible().unwrap_or_else(Task::none)
}

/// The crate a track is added to.
///
/// The chosen crate is the target.  Without a chosen crate the only
/// crate of the library is the target, so that a library with a single
/// crate needs no extra click.
pub fn target_crate(state: &AppState) -> Option<i64> {
    if let Some(selected) = state.selected_manual_crate {
        return Some(selected);
    }

    match state.manual_crates.as_slice() {
        [only] => Some(only.id),
        _ => None,
    }
}

/// Change the name of the crate that is about to be written.
pub fn set_name(state: &mut AppState, text: String) {
    state.manual_crate_name_input = text;
}
