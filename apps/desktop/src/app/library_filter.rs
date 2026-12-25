// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_filter.rs — the filters of the track list.
//!
//! The list of the library carries three filters: the free text of the
//! search field, the range of the tempo and the harmonic filter, which
//! only shows the tracks that fit to the keys on the decks.  A smart
//! crate adds its own rules on top of them.
//!
//! The logic lives in its own file so that the panels stay thin and
//! the behaviour can be tested without a window.

use iced::Task;

use super::{AppState, Message};
use crate::model;

/// Switch the harmonic filter on or off.
///
/// The filter needs a reference: without a key on one of the decks it
/// could not decide which tracks fit.  The filter therefore answers
/// with the list it knows, and the panels keep the chip quiet when
/// there is no reference at all.
pub fn toggle_harmonic_filter(state: &mut AppState) -> Task<Message> {
    state.harmonic_filter = !state.harmonic_filter;
    recompute_visible(state).unwrap_or_else(Task::none)
}

/// Switch the filter by the key of the focused deck on or off.
///
/// The filter needs a reference: without a key on the deck that has
/// the focus it could not decide which tracks fit.  The button of the
/// studio stays quiet in that case, and the function answers with the
/// list it knows.
pub fn toggle_focused_key_filter(state: &mut AppState) -> Task<Message> {
    state.focused_key_filter = !state.focused_key_filter;
    recompute_visible(state).unwrap_or_else(Task::none)
}

/// Clear the search field.
pub fn clear_search(state: &mut AppState) -> Task<Message> {
    state.filter_text.clear();
    recompute_visible(state).unwrap_or_else(Task::none)
}

/// Take every crate filter away.
///
/// The smart crate and the manual crate are two filters of their own,
/// but the entry **All Tracks** means every track of the library: both
/// of them are taken away, so the table does not keep the members of a
/// crate that the user has just left.
pub fn select_all_tracks(state: &mut AppState) -> Task<Message> {
    state.selected_smart_crate = None;
    state.selected_manual_crate = None;
    recompute_visible(state).unwrap_or_else(Task::none)
}

/// Filter and sort the loaded tracks.
///
/// The filters are applied one after the other, and every one of them
/// narrows the list: the search text first, the range of the tempo
/// afterwards, then the rules of the chosen smart crate and finally
/// the harmonic filter.  A track has to answer to all of them to be
/// shown.
///
/// The answer is the task that scrolls the list: a filter that moved
/// the selection of the DJ brings its row onto the screen.  The answer
/// is `None` when the selection did not move.
pub fn recompute_visible(state: &mut AppState) -> Option<Task<Message>> {
    let mut visible = model::filter_tracks(&state.tracks, &state.filter_text);

    visible = model::filter_tracks_by_tempo(
        &visible,
        state.bpm_min_input.trim().parse().ok(),
        state.bpm_max_input.trim().parse().ok(),
    );

    // The rules of the crate: the library owns them, so the window only
    // asks whether a track belongs to the crate.
    if let Some(crate_) = state.selected_crate() {
        visible.retain(|track| crate_.matches(track));
    }

    // The members of a manual crate: the library owns the membership, so
    // the window only knows the numbers of the tracks that are in it.
    // A crate whose membership was not read yet holds no visible track.
    if let Some(crate_id) = state.selected_manual_crate {
        match state.manual_crate_members.get(&crate_id) {
            Some(members) => visible.retain(|track| members.contains(&track.id)),
            None => visible.clear(),
        }
    }

    if state.harmonic_filter {
        let references = state.dj.deck_keys();
        visible = model::filter_tracks_harmonically(&visible, &references);
    }

    // The filter by the key of the focused deck: it narrows the list
    // down to the tracks that fit to the key the DJ mixes with.  A
    // focused deck without a known key decides nothing, so the list
    // stays as it is.
    if state.focused_key_filter {
        if let Some(key) = state.dj.focused_deck_key() {
            visible = model::filter_tracks_harmonically(&visible, &[key]);
        }
    }

    model::sort_tracks(&mut visible, state.sort_key);
    state.visible_tracks = visible;

    // The filter may have hidden the track the DJ had selected: the
    // selection follows the list, so that it never points at a row
    // that is not on the screen.  The list follows the selection: the
    // row of the DJ comes onto the screen.
    super::library_selection::resync(state)
}
