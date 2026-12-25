// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_navigation_tests.rs — the tests of the navigation of the
//! list of the library.
//!
//! The list of the library is walked with the keyboard: the arrow keys
//! step through the rows, the home key takes the selection to the first
//! row, the end key to the last one and the page keys walk a page at a
//! time.  The keyboard of the DJ comes first: while a text field has the
//! keyboard, the keys belong to the field.
//!
//! The list follows the selection: a filter that moves the selection of
//! the DJ brings its row onto the screen, and a filter that leaves the
//! selection alone leaves the list where the DJ left it.

use iced::keyboard::{key::Named, Key, Modifiers};

use phairdj_core::config::keymap::{Deck, Intent};
use phairdj_library::Track;

use super::library_selection_tests::{press, state_with, track};
use super::*;

/// A list of tracks that is longer than a page.
///
/// The titles carry their number, so that the order of the list is the
/// order of the numbers: a page can be read by its number.
fn long_list(count: usize) -> Vec<Track> {
    (0..count)
        .map(|index| track(&format!("Track {index:02}")))
        .collect()
}

/// Three tracks in the library.
fn three_tracks() -> Vec<Track> {
    vec![track("First"), track("Second"), track("Third")]
}

/// Five tracks whose titles stand in alphabetical order.
///
/// Four of the five titles carry the letter `e` and one does not: a
/// filter on that letter narrows the list down to four tracks without
/// moving the ones that stay.
fn five_tracks() -> Vec<Track> {
    vec![
        track("Cee"),
        track("Dee"),
        track("Eff"),
        track("Goh"),
        track("Hee"),
    ]
}

/// The number of rows the list of a test shows at once.
///
/// The page of the keyboard is as tall as the area that shows the rows
/// (see `app/library_scroll.rs`), so the tests measure their list
/// before they walk it.
const ROWS_IN_VIEW: usize = 10;

/// A state whose list was measured.
///
/// A list of a panel reports its size on every redraw: the height of
/// the area is the truth about the size of a page.
fn measured_state(tracks: Vec<Track>) -> AppState {
    let mut state = state_with(tracks);

    let viewport = super::library_scroll::ListViewport {
        height: ROWS_IN_VIEW as f32 * super::library_scroll::LIBRARY_ROW_HEIGHT,
        content_height: 0.0,
        offset: 0.0,
    };

    state.library_scroll.viewport(viewport);
    state.quick_library_scroll.viewport(viewport);

    state
}

/// The arrow key that moves the selection down.
fn press_down(state: &mut AppState) {
    press(state, Key::Named(Named::ArrowDown));
}

// ---------------------------------------------------------------------------
// The home key and the end key
// ---------------------------------------------------------------------------

#[test]
fn the_home_key_takes_the_selection_to_the_first_row() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    press(&mut state, Key::Named(Named::End));
    press(&mut state, Key::Named(Named::Home));

    assert_eq!(state.selected_track, Some(tracks[0].id));
    assert_eq!(state.selected_index, Some(0));
}

#[test]
fn the_end_key_takes_the_selection_to_the_last_row() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    press(&mut state, Key::Named(Named::End));

    assert_eq!(state.selected_track, Some(tracks[2].id));
    assert_eq!(state.selected_index, Some(2));
}

#[test]
fn the_home_key_keeps_the_selection_at_the_first_row_of_a_short_list() {
    // A list of three rows is shorter than a page: the home key has
    // nowhere to go but the first row.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    press(&mut state, Key::Named(Named::Home));
    press(&mut state, Key::Named(Named::Home));

    assert_eq!(state.selected_track, Some(tracks[0].id));
    assert_eq!(state.selected_index, Some(0));
}

#[test]
fn the_end_key_keeps_the_selection_at_the_last_row_of_a_short_list() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    press(&mut state, Key::Named(Named::End));
    press(&mut state, Key::Named(Named::End));

    assert_eq!(state.selected_track, Some(tracks[2].id));
    assert_eq!(state.selected_index, Some(2));
}

#[test]
fn the_home_key_of_a_list_without_tracks_selects_nothing() {
    let mut state = state_with(Vec::new());

    press(&mut state, Key::Named(Named::Home));

    assert_eq!(state.selected_track, None);
    assert_eq!(state.selected_index, None);
}

// ---------------------------------------------------------------------------
// The page keys
// ---------------------------------------------------------------------------

#[test]
fn the_page_down_moves_the_selection_a_page_down() {
    let tracks = long_list(30);
    let mut state = measured_state(tracks.clone());
    state.panel = Panel::Library;

    press_down(&mut state);
    press(&mut state, Key::Named(Named::PageDown));

    assert_eq!(state.selected_index, Some(10));
    assert_eq!(state.selected_track, Some(tracks[10].id));
}

#[test]
fn the_page_up_moves_the_selection_a_page_up() {
    let tracks = long_list(30);
    let mut state = measured_state(tracks.clone());
    state.panel = Panel::Library;

    press(&mut state, Key::Named(Named::End));
    press(&mut state, Key::Named(Named::PageUp));

    assert_eq!(state.selected_index, Some(19));
    assert_eq!(state.selected_track, Some(tracks[19].id));
}

#[test]
fn the_page_down_stops_at_the_last_row() {
    // The list holds twelve rows: the page goes down to the tenth row
    // and the next page takes the last one.
    let tracks = long_list(12);
    let mut state = measured_state(tracks.clone());
    state.panel = Panel::Library;

    press_down(&mut state);
    press(&mut state, Key::Named(Named::PageDown));
    press(&mut state, Key::Named(Named::PageDown));

    assert_eq!(state.selected_index, Some(11));
    assert_eq!(state.selected_track, Some(tracks[11].id));
}

#[test]
fn the_page_up_stops_at_the_first_row() {
    let tracks = long_list(30);
    let mut state = measured_state(tracks.clone());
    state.panel = Panel::Library;

    press_down(&mut state);
    press(&mut state, Key::Named(Named::PageUp));

    assert_eq!(state.selected_index, Some(0));
    assert_eq!(state.selected_track, Some(tracks[0].id));
}

#[test]
fn the_page_down_of_a_short_list_takes_the_last_row() {
    // A list of three rows is shorter than a page: the page goes down to
    // the last row of the list.
    let tracks = three_tracks();
    let mut state = measured_state(tracks.clone());

    press(&mut state, Key::Named(Named::PageDown));

    assert_eq!(state.selected_index, Some(2));
    assert_eq!(state.selected_track, Some(tracks[2].id));
}

#[test]
fn the_page_up_of_a_short_list_takes_the_first_row() {
    let tracks = three_tracks();
    let mut state = measured_state(tracks.clone());

    press(&mut state, Key::Named(Named::PageUp));

    assert_eq!(state.selected_index, Some(0));
    assert_eq!(state.selected_track, Some(tracks[0].id));
}

#[test]
fn the_page_down_without_a_selection_takes_the_first_page() {
    // A list without a selection starts at its first row, so that a
    // page goes down from there.
    let tracks = long_list(30);
    let mut state = measured_state(tracks.clone());
    state.panel = Panel::Library;

    press(&mut state, Key::Named(Named::PageDown));

    assert_eq!(state.selected_index, Some(10));
    assert_eq!(state.selected_track, Some(tracks[10].id));
}

#[test]
fn the_page_up_without_a_selection_takes_the_first_row() {
    let tracks = long_list(30);
    let mut state = measured_state(tracks.clone());
    state.panel = Panel::Library;

    press(&mut state, Key::Named(Named::PageUp));

    assert_eq!(state.selected_index, Some(0));
    assert_eq!(state.selected_track, Some(tracks[0].id));
}

#[test]
fn the_page_follows_the_height_the_list_reported() {
    // The page is as tall as the area that shows the rows: a list that
    // shows three rows at once walks three rows with the page key.
    let tracks = long_list(30);
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Library;

    state
        .library_scroll
        .viewport(super::library_scroll::ListViewport {
            height: 3.0 * super::library_scroll::LIBRARY_ROW_HEIGHT,
            content_height: 0.0,
            offset: 0.0,
        });

    press_down(&mut state);
    press(&mut state, Key::Named(Named::PageDown));

    assert_eq!(
        state.selected_index,
        Some(3),
        "the page walks as far as the DJ sees at once"
    );
    assert_eq!(state.selected_track, Some(tracks[3].id));
}

#[test]
fn the_page_of_a_list_that_was_not_measured_holds_one_row() {
    // The height of the area is not known yet: the page holds one row,
    // so that the page keys still move the selection.
    let tracks = long_list(30);
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Library;

    press_down(&mut state);
    press(&mut state, Key::Named(Named::PageDown));

    assert_eq!(
        state.selected_index,
        Some(1),
        "an unmeasured list walks a single row with the page key"
    );
    assert_eq!(state.selected_track, Some(tracks[1].id));
}

// ---------------------------------------------------------------------------
// The keys of the list
// ---------------------------------------------------------------------------

#[test]
fn the_keys_of_the_list_are_the_keys_that_move_the_selection() {
    let list = super::library_selection::answers_the_list_key;

    assert!(list(&Key::Named(Named::ArrowUp)));
    assert!(list(&Key::Named(Named::ArrowDown)));
    assert!(list(&Key::Named(Named::Home)));
    assert!(list(&Key::Named(Named::End)));
    assert!(list(&Key::Named(Named::PageUp)));
    assert!(list(&Key::Named(Named::PageDown)));
    assert!(list(&Key::Named(Named::Enter)));
}

#[test]
fn a_character_key_does_not_belong_to_the_list() {
    // The keys that carry text belong to the field of the DJ.
    let list = super::library_selection::answers_the_list_key;

    assert!(!list(&Key::Character("a".into())));
    assert!(!list(&Key::Named(Named::Tab)));
}

// ---------------------------------------------------------------------------
// The keyboard of the DJ
// ---------------------------------------------------------------------------

#[test]
fn the_home_key_waits_while_the_dj_types() {
    let mut state = state_with(long_list(30));

    super::typing::begin(&mut state, super::TextField::LibrarySearch);

    press(&mut state, Key::Named(Named::Home));

    assert_eq!(
        state.selected_track, None,
        "the keys of the list belong to the field of the DJ"
    );
}

#[test]
fn the_end_key_waits_while_the_dj_types() {
    let mut state = state_with(long_list(30));

    super::typing::begin(&mut state, super::TextField::LibrarySearch);

    press(&mut state, Key::Named(Named::End));

    assert_eq!(state.selected_track, None);
}

#[test]
fn the_page_keys_wait_while_the_dj_types() {
    let mut state = state_with(long_list(30));
    state.panel = Panel::Library;

    super::typing::begin(&mut state, super::TextField::LibrarySearch);

    press(&mut state, Key::Named(Named::PageDown));

    assert_eq!(state.selected_track, None);
    assert_eq!(state.selected_index, None);
}

#[test]
fn the_home_key_waits_while_a_binding_waits_for_a_new_key() {
    let mut state = state_with(long_list(30));

    state.shortcuts_rebind = Some(Intent::TogglePlay { deck: Deck::A });

    press(&mut state, Key::Named(Named::Home));

    assert_eq!(state.selected_track, None);
}

#[test]
fn the_home_key_with_a_modifier_belongs_to_the_studio() {
    let mut state = state_with(long_list(30));

    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::Home), Modifiers::CTRL),
    );

    assert_eq!(state.selected_track, None);
}

// ---------------------------------------------------------------------------
// The list follows the selection
// ---------------------------------------------------------------------------

#[test]
fn the_resync_answers_nothing_when_the_selection_stays() {
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[1].id));

    // The list is computed again and the selection stays where it is:
    // the list of the DJ does not move.
    let scrolled = super::library_selection::resync(&mut state);

    assert!(
        scrolled.is_none(),
        "a selection that stays does not move the list"
    );
}

#[test]
fn the_resync_answers_nothing_without_a_selection() {
    let mut state = state_with(five_tracks());

    let scrolled = super::library_selection::resync(&mut state);

    assert!(scrolled.is_none());
}

#[test]
fn the_filter_answers_a_scroll_task_when_it_moves_the_selection() {
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Library;

    let _ = update(&mut state, Message::TrackRowClicked(tracks[3].id));

    // The filter hides the selected track: the selection moves to the
    // row that took its place, and the list follows it.
    let scrolled = state.set_filter("e".to_string());

    assert!(
        scrolled.is_some(),
        "a filter that moves the selection scrolls the list"
    );
    assert_eq!(state.selected_track, Some(tracks[4].id));
    assert_eq!(state.selected_index, Some(3));
}

#[test]
fn the_filter_answers_nothing_when_the_selection_stays() {
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[1].id));

    // The filter shows the same tracks in the same order: the selection
    // stays where it is and the list does not move.
    let scrolled = state.set_filter("Artist".to_string());

    assert!(
        scrolled.is_none(),
        "a filter that keeps the selection does not move the list"
    );
    assert_eq!(state.selected_track, Some(tracks[1].id));
}

#[test]
fn the_search_field_scrolls_the_list_to_the_selection_it_moved() {
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Library;

    let _ = update(&mut state, Message::TrackRowClicked(tracks[3].id));

    let _ = update(&mut state, Message::FilterChanged("e".to_string()));

    assert_eq!(state.selected_track, Some(tracks[4].id));
    assert_eq!(
        state.library_scroll.offset(),
        4.0 * super::library_scroll::LIBRARY_ROW_HEIGHT,
        "the row of the DJ comes onto the screen"
    );
}

#[test]
fn the_list_stays_where_the_dj_left_it_when_the_selection_does_not_move() {
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Library;

    // The DJ walks to the end of the list: the list follows him.
    press(&mut state, Key::Named(Named::End));
    let offset = state.library_scroll.offset();
    assert!(offset > 0.0, "the list follows the selection");

    // The filter keeps every track of the list and every track keeps
    // its row: the selection stays and the list stays where the DJ
    // left it.
    let _ = update(&mut state, Message::FilterChanged("Artist".to_string()));

    assert_eq!(state.selected_track, Some(tracks[4].id));
    assert_eq!(state.selected_index, Some(4));
    assert_eq!(
        state.library_scroll.offset(),
        offset,
        "the list does not move for a selection that stays"
    );
}

#[test]
fn the_list_follows_the_selection_when_the_filter_moves_its_row() {
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Library;

    // The DJ walks to the end of the list.
    press(&mut state, Key::Named(Named::End));
    assert_eq!(state.selected_track, Some(tracks[4].id));

    // The filter narrows the list down to the selected track: the track
    // stays in the list, but it stands at another row, and the list
    // follows it.
    let _ = update(&mut state, Message::FilterChanged("Hee".to_string()));

    assert_eq!(state.selected_track, Some(tracks[4].id));
    assert_eq!(state.selected_index, Some(0));
    assert_eq!(
        state.library_scroll.offset(),
        super::library_scroll::LIBRARY_ROW_HEIGHT,
        "the row of the DJ comes onto the screen"
    );
}
