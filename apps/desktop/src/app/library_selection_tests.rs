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
fn track(title: &str) -> Track {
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
fn state_with(tracks: Vec<Track>) -> AppState {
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

/// Press a key in the window.
fn press(state: &mut AppState, key: Key) {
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
