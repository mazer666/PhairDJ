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
//! The window remembers the place of the selected track in the list
//! (`selected_index`): a filter that hides the track moves the selection
//! to the row that took its place, and the DJ keeps the place in the
//! list he was at.
//!
//! Three things move the selection:
//!
//!   * a click on the row of a track selects that track;
//!   * the arrow keys move the selection through the tracks the panel
//!     shows — the selection stays inside the list, it never leaves it;
//!   * the enter key loads the selected track onto the deck that has
//!     the focus.
//!
//! The page keys move the selection a page at a time, the home key
//! takes it to the first row of the list and the end key to the last
//! one: they walk through the list the same way the arrow keys do.
//!
//! The keyboard of the DJ comes first: while a text field has the
//! keyboard, the arrow keys belong to the field and the selection does
//! not move (see `app/typing.rs`).
//!
//! The list follows the selection: a selection that moves brings its
//! row onto the screen, and a filter that moves the selection brings it
//! along (see [`resync`]).

use iced::keyboard::{key::Named, Key, Modifiers};
use iced::Task;

use phairdj_core::TrackId;
use phairdj_library::Track;

use super::{library_scroll, AppState, Message, Panel};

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
    /// The first row of the list.
    First,
    /// The last row of the list.
    Last,
    /// A page up: a number of rows towards the first row.
    PageUp,
    /// A page down: a number of rows towards the last row.
    PageDown,
}

/// The keys that belong to the list of the library.
///
/// The list walks through the rows with the arrow keys, jumps to the
/// first and to the last row with the home and the end key, walks a
/// page at a time with the page keys and loads the selected track with
/// the enter key.
///
/// The keys of the list are the keys of the DJ while he types: a text
/// field that has the keyboard takes them first (see `app/typing.rs`).
pub fn answers_the_list_key(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(Named::ArrowUp)
            | Key::Named(Named::ArrowDown)
            | Key::Named(Named::Home)
            | Key::Named(Named::End)
            | Key::Named(Named::PageUp)
            | Key::Named(Named::PageDown)
            | Key::Named(Named::Enter)
    )
}

/// The tracks the panel of the window shows.
///
/// The studio shows the quick library, the library panel shows the
/// table of the tracks; both show the filtered list of the library, and
/// the quick library shows the first rows of it.
pub fn listed_tracks(state: &AppState) -> &[Track] {
    match state.panel {
        Panel::Studio => crate::panels::studio::quick_library::table::shown_tracks(state),
        _ => &state.visible_tracks,
    }
}

/// Bring the selection back into the list.
///
/// A filter that hides the selected track leaves the selection on a row
/// that is not on the screen any more.  The selection then moves to the
/// row that took its place: the place of the DJ in the list is kept, so
/// that a filter that narrows the list down does not throw the
/// selection back to the first row.  The selection goes away when the
/// list is empty.  A selection that still points at a track of the list
/// stays where it is: the filter does not move the selection of the DJ.
///
/// The list of the library is the list of the whole window and not the
/// list of the panel that has the focus: the selection therefore
/// survives the change of the panel, even when the quick library of the
/// studio shows fewer tracks than the library panel.
///
/// The answer is the task that scrolls the list: a filter that moved
/// the selection brings its row onto the screen, so that the DJ sees
/// the track he has selected.  The answer is `None` when the selection
/// did not move: the list stays where the DJ left it.
pub fn resync(state: &mut AppState) -> Option<Task<Message>> {
    let previous_track = state.selected_track;
    let previous_index = state.selected_index;

    let Some(selected) = state.selected_track else {
        state.selected_index = None;
        return None;
    };

    let tracks = &state.visible_tracks;

    let (next_track, next_index) = match tracks.iter().position(|track| track.id == selected) {
        Some(index) => (Some(selected), Some(index)),
        None => {
            // The filter has hidden the selected track: the row at the
            // same index takes its place, or the last row of the list
            // when the list has become shorter than that.
            let wanted = state.selected_index.unwrap_or(0);
            let index = wanted.min(tracks.len().saturating_sub(1));

            (
                tracks.get(index).map(|track| track.id),
                tracks.get(index).map(|_| index),
            )
        }
    };

    state.selected_track = next_track;
    state.selected_index = next_index;

    // The list has not moved the selection: the row of the DJ stands
    // where it stood, and the list stays where the DJ left it.
    if previous_track == state.selected_track && previous_index == state.selected_index {
        return None;
    }

    // The selection has moved: its row may lie outside of the screen
    // now, so the list follows the selection.
    let index = next_index?;
    scroll_to_selection(state, index)
}

/// Scroll the list of the panel so that the selected row stays visible.
///
/// The list follows the selection: a row that would leave the screen
/// moves the list, and a row that is already in view leaves the list
/// where it is.
///
/// The answer is `None` when the list does not have to move: the row is
/// already in view, or the row is not on the screen of this list at
/// all — the quick library of the studio shows the first rows of the
/// library only.
fn scroll_to_selection(state: &mut AppState, index: usize) -> Option<Task<Message>> {
    let rows = match state.panel {
        Panel::Studio => crate::panels::studio::quick_library::table::shown_tracks(state).len(),
        _ => state.visible_tracks.len(),
    };

    // The row is not on the screen of this list: there is nothing to
    // scroll to.
    if index >= rows {
        return None;
    }

    let (list, scroll) = match state.panel {
        Panel::Studio => (
            library_scroll::TrackList::QuickLibrary,
            &mut state.quick_library_scroll,
        ),
        Panel::Library => (
            library_scroll::TrackList::Library,
            &mut state.library_scroll,
        ),
        _ => return None,
    };

    scroll.rows(rows + library_scroll::HEAD_ROWS);

    let offset = scroll.scroll_target(index)?;

    Some(library_scroll::ListScroll::scroll_task(list, offset))
}

/// The number of rows a page of the list of the panel holds.
///
/// The page is as tall as the area that shows the rows: the page of the
/// quick library of the studio and the page of the table of the library
/// panel are as different as their areas are.  A list that was not
/// measured yet has the smallest page there is, so that the page keys
/// still move the selection.
fn page_rows(state: &AppState) -> usize {
    let height = match state.panel {
        Panel::Studio => state.quick_library_scroll.viewport_height(),
        _ => state.library_scroll.viewport_height(),
    };

    library_scroll::measured_page_rows(height)
}

/// Move the selection by one step through the tracks the panel shows.
///
/// The selection stays inside the list: a step beyond the first row
/// keeps the first row, a step beyond the last row keeps the last one.
/// A list without a track has no selection at all.
///
/// The page keys walk a page at a time (see [`page_rows`]): the page
/// goes up to the first row and the page goes down to the last one.  A
/// list without a selection starts at its first row, so that a page goes
/// down from there.
///
/// The task that comes with the answer scrolls the list, so that the
/// selected row stays on the screen.
pub fn move_selection(state: &mut AppState, step: SelectionStep) -> Option<Task<Message>> {
    let tracks = listed_tracks(state);

    if tracks.is_empty() {
        state.selected_track = None;
        state.selected_index = None;
        return None;
    }

    let current = state
        .selected_track
        .and_then(|selected| tracks.iter().position(|track| track.id == selected));

    let last = tracks.len() - 1;
    let page = page_rows(state);

    let next = match (current, step) {
        (Some(index), SelectionStep::Down) => (index + 1).min(last),
        (Some(index), SelectionStep::Up) => index.saturating_sub(1),
        (Some(_), SelectionStep::First) => 0,
        (Some(_), SelectionStep::Last) => last,
        (Some(index), SelectionStep::PageUp) => index.saturating_sub(page),
        (Some(index), SelectionStep::PageDown) => (index + page).min(last),
        (None, SelectionStep::Down) => 0,
        (None, SelectionStep::Up) => last,
        (None, SelectionStep::First) => 0,
        (None, SelectionStep::Last) => last,
        (None, SelectionStep::PageUp) => 0,
        (None, SelectionStep::PageDown) => page.min(last),
    };

    state.selected_track = Some(tracks[next].id);
    state.selected_index = Some(next);

    scroll_to_selection(state, next)
}

/// Select a track of the library.
///
/// The click of the DJ on the row of a track selects the track: the
/// row stands out, and the enter key loads it onto the deck that has
/// the focus.  The place of the track in the list is remembered as
/// well: a filter that hides the track later on moves the selection to
/// the row that took its place.
pub fn select(state: &mut AppState, track_id: TrackId) {
    state.selected_track = Some(track_id);
    state.selected_index = state
        .visible_tracks
        .iter()
        .position(|track| track.id == track_id);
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
///
/// The arrow keys walk through the rows, the home key takes the
/// selection to the first row, the end key to the last one and the
/// page keys walk a page at a time.
pub fn handle_key(state: &mut AppState, key: &Key, modifiers: Modifiers) -> Option<Task<Message>> {
    if !answers_keys(state) || !modifiers.is_empty() {
        return None;
    }

    let step = match key {
        Key::Named(Named::ArrowDown) => SelectionStep::Down,
        Key::Named(Named::ArrowUp) => SelectionStep::Up,
        Key::Named(Named::Home) => SelectionStep::First,
        Key::Named(Named::End) => SelectionStep::Last,
        Key::Named(Named::PageUp) => SelectionStep::PageUp,
        Key::Named(Named::PageDown) => SelectionStep::PageDown,
        Key::Named(Named::Enter) => return Some(load_selected(state)),
        _ => return None,
    };

    let scroll = move_selection(state, step);
    Some(scroll.unwrap_or_else(Task::none))
}
