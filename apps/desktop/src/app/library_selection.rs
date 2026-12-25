// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_selection.rs — the track the DJ has selected.
//!
//! The list of the library carries a selection: the row that stands out
//! and that the keyboard moves over.  The selection belongs to the
//! window and not to a panel, so that the quick library of the studio
//! and the library panel show the same track as selected.
//!
//! Three things move the selection:
//!
//!   * a click on the row of a track selects that track;
//!   * the arrow keys move the selection through the tracks the panel
//!     shows — the selection stays inside the list, it never leaves it;
//!   * the enter key loads the selected track onto the deck that has
//!     the focus.
//!
//! The keyboard of the DJ comes first: while a text field has the
//! keyboard, the arrow keys belong to the field and the selection does
//! not move (see `app/typing.rs`).

use iced::keyboard::{key::Named, Key, Modifiers};
use iced::Task;

use phairdj_core::TrackId;
use phairdj_library::Track;

use super::{AppState, Message, Panel};

/// Whether the list of the library answers the keys.
///
/// The studio shows the quick library and the library panel shows the
/// table of the tracks; in the other panels the list is not on the
/// screen, and the keys belong to the panel.
fn answers_keys(state: &AppState) -> bool {
    matches!(state.panel, Panel::Studio | Panel::Library)
}

/// The direction of a step of the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionStep {
    /// One row up.
    Up,
    /// One row down.
    Down,
}

/// The tracks the panel of the window shows.
///
/// The studio shows the quick library, the library panel shows the
/// table of the tracks; both show the filtered list of the library, and
/// the quick library shows the first rows of it.
fn listed_tracks(state: &AppState) -> &[Track] {
    match state.panel {
        Panel::Studio => crate::panels::studio::quick_library::table::shown_tracks(state),
        _ => &state.visible_tracks,
    }
}

/// Move the selection by one step through the tracks the panel shows.
///
/// The selection stays inside the list: a step beyond the first row
/// keeps the first row, a step beyond the last row keeps the last one.
/// A list without a track has no selection at all.
pub fn move_selection(state: &mut AppState, step: SelectionStep) {
    let tracks = listed_tracks(state);

    if tracks.is_empty() {
        state.selected_track = None;
        return;
    }

    let current = state
        .selected_track
        .and_then(|selected| tracks.iter().position(|track| track.id == selected));

    let next = match (current, step) {
        (Some(index), SelectionStep::Down) => (index + 1).min(tracks.len() - 1),
        (Some(index), SelectionStep::Up) => index.saturating_sub(1),
        (None, SelectionStep::Down) => 0,
        (None, SelectionStep::Up) => tracks.len() - 1,
    };

    state.selected_track = Some(tracks[next].id);
}

/// Select a track of the library.
///
/// The click of the DJ on the row of a track selects the track: the
/// row stands out, and the enter key loads it onto the deck that has
/// the focus.
pub fn select(state: &mut AppState, track_id: TrackId) {
    state.selected_track = Some(track_id);
}

/// Load the selected track onto the deck that has the focus.
///
/// The deck that has the focus is the deck the DJ works with: the
/// track lands where he expects it.  A selection that names no track
/// loads nothing.
pub fn load_selected(state: &mut AppState) -> Task<Message> {
    let Some(selected) = state.selected_track else {
        return Task::none();
    };

    super::update::library::load_onto_the_focused_deck(state, selected)
}

/// Answer a key press that belongs to the list of the library.
///
/// The answer is `None` when the key means nothing for the list: the
/// key then belongs to the map of the studio.  A key with a modifier
/// belongs to the map as well: `Ctrl+ArrowDown` is a binding of the
/// studio, and not a step of the selection.
pub fn handle_key(state: &mut AppState, key: &Key, modifiers: Modifiers) -> Option<Task<Message>> {
    if !answers_keys(state) || !modifiers.is_empty() {
        return None;
    }

    match key {
        Key::Named(Named::ArrowDown) => {
            move_selection(state, SelectionStep::Down);
            Some(Task::none())
        }
        Key::Named(Named::ArrowUp) => {
            move_selection(state, SelectionStep::Up);
            Some(Task::none())
        }
        Key::Named(Named::Enter) => Some(load_selected(state)),
        _ => None,
    }
}
