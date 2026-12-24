// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_filter.rs — the filters of the track list.
//!
//! The list of the library carries two filters: the free text of the
//! search field and the harmonic filter, which only shows the tracks
//! that fit to the keys on the decks.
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
    recompute_visible(state);
    Task::none()
}

/// Clear the search field.
pub fn clear_search(state: &mut AppState) -> Task<Message> {
    state.filter_text.clear();
    recompute_visible(state);
    Task::none()
}

/// Filter and sort the loaded tracks.
///
/// The search text comes first, the harmonic filter afterwards: the
/// list shows the tracks that match the text *and* fit to the decks.
pub fn recompute_visible(state: &mut AppState) {
    let mut visible = model::filter_tracks(&state.tracks, &state.filter_text);

    if state.harmonic_filter {
        let references = state.dj.deck_keys();
        visible = model::filter_tracks_harmonically(&visible, &references);
    }

    model::sort_tracks(&mut visible, state.sort_key);
    state.visible_tracks = visible;
}
