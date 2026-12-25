// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_selection_tests.rs — the tests of the selection of the
//! list of the library.
//!
//! The list carries a selection: a click selects the track of the row,
//! the arrow keys move the selection through the tracks the panel shows,
//! and the enter key loads the selected track onto the deck that has
//! the focus.  The keyboard of the DJ comes first: while a text field
//! has the keyboard, the keys belong to the field.

use iced::keyboard::{key::Named, Key, Modifiers};

use phairdj_core::config::keymap::{Deck, Intent};
use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, StemsState, Track};

use super::*;

/// A track of the library.
///
/// The helper is shared with the tests of the navigation of the list
/// (`app/library_navigation_tests.rs`).
pub(super) fn track(title: &str) -> Track {
    Track {
        id: TrackId::new(),
        path: format!("/music/{title}.flac"),
        rel_path: None,
        title: Some(title.to_string()),
        artist: Some("Artist".to_string()),
        album: Some("Album".to_string()),
        duration_ms: Some(180_000),
        bpm: Some(128.0),
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: AnalysisState::Done,
        stems_state: StemsState::Pending,
        content_hash: None,
        file_size_bytes: None,
        file_mtime_ms: None,
        loudness_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
        notes: None,
    }
}

/// A state with the given tracks in the library.
///
/// The state is built in a temporary directory, so no test ever touches
/// a real user path.
///
/// The helper is shared with the tests of the navigation of the list
/// (`app/library_navigation_tests.rs`).
pub(super) fn state_with(tracks: Vec<Track>) -> AppState {
    let directory = tempfile::tempdir().expect("the temporary directory exists");

    let mut state = bootstrap_with(&BootstrapPaths {
        settings_file: directory.path().join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.path().join("library.db"),
        cache_root: directory.path().join("cache"),
    });

    state.tracks = tracks;
    state.recompute_visible();
    state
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

/// Press a key in the window.
///
/// The helper is shared with the tests of the navigation of the list
/// (`app/library_navigation_tests.rs`).
pub(super) fn press(state: &mut AppState, key: Key) {
    let _ = update(state, Message::KeyPressed(key, Modifiers::default()));
}

/// Press the arrow key that moves the selection down.
fn press_down(state: &mut AppState) {
    press(state, Key::Named(Named::ArrowDown));
}

/// Press the arrow key that moves the selection up.
fn press_up(state: &mut AppState) {
    press(state, Key::Named(Named::ArrowUp));
}

/// The titles of the tracks the state has selected.
fn selected_title(state: &AppState) -> Option<String> {
    let selected = state.selected_track?;
    state
        .tracks
        .iter()
        .find(|track| track.id == selected)
        .and_then(|track| track.title.clone())
}

// ---------------------------------------------------------------------------
// The click
// ---------------------------------------------------------------------------

#[test]
fn the_click_on_a_row_selects_the_track() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[1].id));

    assert_eq!(state.selected_track, Some(tracks[1].id));
    assert_eq!(selected_title(&state).as_deref(), Some("Second"));
}

#[test]
fn the_click_on_a_row_loads_nothing() {
    // The click selects the track; the double click loads it.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[0].id));

    assert_eq!(state.dj.deck(0).track_id, None);
    assert_eq!(state.dj.deck(1).track_id, None);
}

// ---------------------------------------------------------------------------
// The arrow keys
// ---------------------------------------------------------------------------

#[test]
fn the_arrow_down_moves_the_selection_down_through_the_list() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    // The first step selects the first track.
    press_down(&mut state);
    assert_eq!(state.selected_track, Some(tracks[0].id));

    // The next steps walk down the list.
    press_down(&mut state);
    assert_eq!(state.selected_track, Some(tracks[1].id));

    press_down(&mut state);
    assert_eq!(state.selected_track, Some(tracks[2].id));
}

#[test]
fn the_arrow_up_moves_the_selection_up_through_the_list() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    // The first step selects the last track: the DJ reaches the end of
    // the list without walking through it.
    press_up(&mut state);
    assert_eq!(state.selected_track, Some(tracks[2].id));

    press_up(&mut state);
    assert_eq!(state.selected_track, Some(tracks[1].id));

    press_up(&mut state);
    assert_eq!(state.selected_track, Some(tracks[0].id));
}

#[test]
fn the_selection_stays_at_the_first_row() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    press_down(&mut state);
    press_up(&mut state);

    assert_eq!(
        state.selected_track,
        Some(tracks[0].id),
        "the selection does not walk out of the list"
    );
}

#[test]
fn the_selection_stays_at_the_last_row() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    press_down(&mut state);
    press_down(&mut state);
    press_down(&mut state);
    press_down(&mut state);

    assert_eq!(
        state.selected_track,
        Some(tracks[2].id),
        "the selection does not walk out of the list"
    );
}

#[test]
fn the_selection_of_a_list_without_tracks_is_empty() {
    let mut state = state_with(Vec::new());

    press_down(&mut state);

    assert_eq!(state.selected_track, None);
}

#[test]
fn the_selection_moves_in_the_library_panel() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Library;

    press_down(&mut state);
    press_down(&mut state);

    assert_eq!(state.selected_track, Some(tracks[1].id));
}

#[test]
fn the_selection_does_not_move_in_a_panel_without_a_list() {
    // The lyrics panel shows no list of tracks: the keys of the list
    // belong to the panel.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Lyrics;

    press_down(&mut state);

    assert_eq!(state.selected_track, None);
}

// ---------------------------------------------------------------------------
// The enter key
// ---------------------------------------------------------------------------

#[test]
fn the_enter_key_loads_the_selected_track_onto_the_focused_deck() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    press_down(&mut state);
    press_down(&mut state);
    press(&mut state, Key::Named(Named::Enter));

    assert_eq!(
        state.dj.deck(state.dj.focused_deck() as u32).track_id,
        Some(tracks[1].id),
        "the selected track lies on the deck that has the focus"
    );
}

#[test]
fn the_enter_key_loads_the_track_onto_deck_b_when_deck_b_has_the_focus() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(
        &mut state,
        Message::Dj(crate::dj::DjMessage::SetFocusedDeck(1)),
    );

    press_down(&mut state);
    press(&mut state, Key::Named(Named::Enter));

    assert_eq!(state.dj.deck(1).track_id, Some(tracks[0].id));
    assert_eq!(state.dj.deck(0).track_id, None);
}

#[test]
fn the_enter_key_loads_nothing_without_a_selection() {
    let mut state = state_with(three_tracks());

    press(&mut state, Key::Named(Named::Enter));

    assert_eq!(state.dj.deck(0).track_id, None);
    assert_eq!(state.dj.deck(1).track_id, None);
}

// ---------------------------------------------------------------------------
// The keyboard of the DJ
// ---------------------------------------------------------------------------
#[test]
fn the_arrow_keys_wait_while_the_dj_types() {
    // The keys belong to the field of the DJ: the selection does not
    // move while he searches.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    super::typing::begin(&mut state, super::TextField::LibrarySearch);

    press_down(&mut state);

    assert_eq!(
        state.selected_track, None,
        "the keys of the list belong to the field of the DJ"
    );
}

#[test]
fn the_enter_key_waits_while_the_dj_types() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    press_down(&mut state);
    super::typing::begin(&mut state, super::TextField::LibrarySearch);

    press(&mut state, Key::Named(Named::Enter));

    assert_eq!(state.dj.deck(0).track_id, None);
    assert_eq!(state.dj.deck(1).track_id, None);
}

#[test]
fn the_arrow_keys_wait_while_a_binding_waits_for_a_new_key() {
    // A binding that waits for a new key takes the key first: the
    // selection of the list does not move.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    state.shortcuts_rebind = Some(Intent::TogglePlay { deck: Deck::A });

    press_down(&mut state);

    assert_eq!(state.selected_track, None);
}

#[test]
fn the_arrow_keys_with_a_modifier_belong_to_the_studio() {
    // `Ctrl+ArrowDown` is a binding of the studio: the selection of the
    // list does not move.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(
        &mut state,
        Message::KeyPressed(Key::Named(Named::ArrowDown), Modifiers::CTRL),
    );

    assert_eq!(state.selected_track, None);
}

// ---------------------------------------------------------------------------
// The filter and the selection
// ---------------------------------------------------------------------------

/// Search for a title and let the filter run.
fn search(state: &mut AppState, text: &str) {
    let _ = update(state, Message::FilterChanged(text.to_string()));
}

#[test]
fn the_selection_stays_when_the_filter_keeps_the_track() {
    // A filter that still shows the selected track does not move the
    // selection of the DJ.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[1].id));
    search(&mut state, "Second");

    assert_eq!(state.selected_track, Some(tracks[1].id));
}

#[test]
fn the_selection_falls_back_to_the_first_visible_track_when_the_filter_hides_it() {
    // The filter hides the selected track: the selection points at a
    // row that is not on the screen any more, so it moves to the first
    // track of the list.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[2].id));
    search(&mut state, "First");

    assert_eq!(
        state.selected_track,
        Some(tracks[0].id),
        "the selection follows the list"
    );
}

#[test]
fn the_selection_keeps_its_place_when_the_filter_narrows_the_list() {
    // The filter hides the selected track in the middle of the list:
    // the selection moves to the row that took its place, and the DJ
    // keeps the place in the list he was at.
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[3].id));
    search(&mut state, "e");

    // The list holds four tracks now, and the selection stays at the
    // fourth row instead of jumping back to the first one.
    assert_eq!(state.selected_track, Some(tracks[4].id));
    assert_eq!(state.selected_index, Some(3));
}

#[test]
fn the_selection_is_clamped_to_the_last_row_when_the_list_becomes_shorter() {
    // The filter leaves fewer tracks than the place of the selection:
    // the selection moves to the last row of the list.
    let tracks = vec![track("Cee"), track("Dee"), track("Goh")];
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[2].id));
    search(&mut state, "e");

    assert_eq!(state.selected_track, Some(tracks[1].id));
    assert_eq!(state.selected_index, Some(1));
}

#[test]
fn the_selection_follows_the_list_when_the_filter_keeps_the_track() {
    // The track stays in the list, but it stands at another row: the
    // place of the selection follows the track.
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[4].id));
    search(&mut state, "e");

    assert_eq!(state.selected_track, Some(tracks[4].id));
    assert_eq!(state.selected_index, Some(3));
}

#[test]
fn the_selection_goes_away_when_the_filter_hides_every_track() {
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[1].id));
    search(&mut state, "nothing matches this");

    assert_eq!(state.selected_track, None);
    assert_eq!(state.selected_index, None);
}

#[test]
fn the_selection_survives_the_change_of_the_panel() {
    // The selection belongs to the window and not to a panel: the DJ
    // finds the same track selected in every panel.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());
    state.panel = Panel::Library;

    let _ = update(&mut state, Message::TrackRowClicked(tracks[1].id));

    let _ = update(&mut state, Message::SelectPanel(Panel::Studio));
    assert_eq!(state.selected_track, Some(tracks[1].id));

    let _ = update(&mut state, Message::SelectPanel(Panel::Settings));
    assert_eq!(state.selected_track, Some(tracks[1].id));

    let _ = update(&mut state, Message::SelectPanel(Panel::Library));
    assert_eq!(state.selected_track, Some(tracks[1].id));
}

#[test]
fn the_selection_survives_a_list_that_is_computed_again_in_the_studio() {
    // The quick library of the studio shows fewer tracks than the
    // library panel.  The selection of a track that stands behind the
    // limit of the quick library is not lost when the list is computed
    // again: the list of the library is the list of the window.
    let tracks = five_tracks();
    let mut state = state_with(tracks.clone());
    state.settings.ui.quick_library_limit = 2;
    state.panel = Panel::Library;

    let _ = update(&mut state, Message::TrackRowClicked(tracks[3].id));
    let _ = update(&mut state, Message::SelectPanel(Panel::Studio));

    // The library is read again after a scan.
    state.recompute_visible();

    assert_eq!(
        state.selected_track,
        Some(tracks[3].id),
        "the selection belongs to the window and not to the panel"
    );
}

#[test]
fn the_selection_stays_when_the_crates_are_taken_away() {
    // The entry "All Tracks" takes the crate filters away; a selection
    // that is still in the list stays where it is.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[1].id));
    let _ = update(&mut state, Message::SelectAllTracks);

    assert_eq!(state.selected_track, Some(tracks[1].id));
}

#[test]
fn the_selection_survives_the_scan_of_the_library() {
    // The library is read again after a scan: a track that is still in
    // the list keeps the selection.
    let tracks = three_tracks();
    let mut state = state_with(tracks.clone());

    let _ = update(&mut state, Message::TrackRowClicked(tracks[1].id));
    state.tracks = tracks.clone();
    state.recompute_visible();

    assert_eq!(state.selected_track, Some(tracks[1].id));
}
