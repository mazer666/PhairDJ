// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/smart_crates.rs — the smart crates of the window.
//!
//! The crates live in the library; the window reads them, writes them
//! and asks the library to filter by them.  The logic lives in its own
//! file so that the panels stay thin and the behaviour can be tested
//! without a window.
//!
//! Two rules of the window are worth naming:
//!
//!   * choosing a crate takes over the filters of the panel: the tempo
//!     inputs and the search field show the rules of the crate, so the
//!     user sees what the crate filters by;
//!   * a crate that was deleted is never restored: the crates of the
//!     user are read again from the database, never merged with the
//!     names of the shell.

use iced::Task;

use phairdj_library::{SmartCrate, SmartCrateFilter};

use super::{AppState, Message};

/// The name a new crate gets when the filters say nothing.
///
/// The name of a crate is what the user reads in the list of the chips;
/// it must say what the crate holds.
const FALLBACK_CRATE_NAME: &str = "Smart Crate";

/// Choose a crate, or every track when the crate is `None`.
///
/// The filters of the panel stay where they are: the rules of the crate
/// are an additional filter, not a replacement of the search and of the
/// tempo bounds the user has typed.  The panel shows the rules of the
/// chosen crate next to the chips.
///
/// The answer carries the task that scrolls the list: a crate that
/// moved the selection of the DJ brings its row onto the screen.
pub fn select(state: &mut AppState, id: Option<i64>) -> Task<Message> {
    state.selected_smart_crate = id;
    state.recompute_visible().unwrap_or_else(Task::none)
}

/// Save the filters of the panel as a new smart crate.
///
/// The crate is written by the library; the window reads the crates
/// again afterwards, so the chip of the new crate appears with the name
/// it has in the database.
pub fn save(state: &mut AppState) -> Task<Message> {
    let filter = current_filter(state);
    let name = crate_name(state, &filter);
    let path = state.library_path.clone();

    Task::perform(
        async move { crate::app::io::save_smart_crate(&path, &name, &filter) },
        Message::SmartCratesLoaded,
    )
}

/// Delete a smart crate.
///
/// The crate is deleted by the library; the tracks of the user are never
/// touched by this.
pub fn delete(state: &mut AppState, id: i64) -> Task<Message> {
    let path = state.library_path.clone();

    Task::perform(
        async move { crate::app::io::delete_smart_crate(&path, id) },
        Message::SmartCratesLoaded,
    )
}

/// Take over the crates that were read from the library.
///
/// A crate that was deleted is forgotten: the selection falls back to
/// every track.
///
/// The answer carries the task that scrolls the list: the list of the
/// DJ can change while the crates are read.
pub fn take_crates(state: &mut AppState, crates: Vec<SmartCrate>) -> Task<Message> {
    state.smart_crates = crates;

    if let Some(selected) = state.selected_smart_crate {
        if !state.smart_crates.iter().any(|value| value.id == selected) {
            state.selected_smart_crate = None;
        }
    }

    state.recompute_visible().unwrap_or_else(Task::none)
}

/// Change the lower bound of the tempo.
///
/// The list is filtered again, so that the DJ sees the tracks that fit
/// to the bound he typed.
pub fn set_bpm_min(state: &mut AppState, text: String) -> Task<Message> {
    state.bpm_min_input = text;
    state.recompute_visible().unwrap_or_else(Task::none)
}

/// Change the upper bound of the tempo.
///
/// The list is filtered again, so that the DJ sees the tracks that fit
/// to the bound he typed.
pub fn set_bpm_max(state: &mut AppState, text: String) -> Task<Message> {
    state.bpm_max_input = text;
    state.recompute_visible().unwrap_or_else(Task::none)
}

/// The rules of the panel, as a crate would store them.
///
/// The rules are the tempo the user typed and the text of the search
/// field; a bound the user did not type is no bound.
pub fn current_filter(state: &AppState) -> SmartCrateFilter {
    SmartCrateFilter {
        bpm_min: parse_bound(&state.bpm_min_input),
        bpm_max: parse_bound(&state.bpm_max_input),
        key_query: None,
        text_query: non_empty(&state.filter_text),
        loudness_min_lufs: None,
        loudness_max_lufs: None,
    }
}

/// The name of a new crate.
///
/// The name says what the crate holds: the text of the search field if
/// there is one, the tempo range otherwise.  A name that is already
/// taken gets a number, so that two crates never share a name.
fn crate_name(state: &AppState, filter: &SmartCrateFilter) -> String {
    let base = match filter.text_query.as_deref() {
        Some(text) => text.to_string(),
        None => match (filter.bpm_min, filter.bpm_max) {
            (Some(min), Some(max)) => format!("BPM {min:.0}-{max:.0}"),
            (Some(min), None) => format!("BPM {min:.0}+"),
            (None, Some(max)) => format!("BPM up to {max:.0}"),
            (None, None) => FALLBACK_CRATE_NAME.to_string(),
        },
    };

    if !state.smart_crates.iter().any(|value| value.name == base) {
        return base;
    }

    for number in 2..100 {
        let candidate = format!("{base} {number}");
        if !state
            .smart_crates
            .iter()
            .any(|value| value.name == candidate)
        {
            return candidate;
        }
    }

    base
}

/// Read a bound the user typed.
///
/// A bound that is not a number is no bound: the list then shows every
/// track instead of nothing.
fn parse_bound(text: &str) -> Option<f32> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<f32>().ok()
}

/// The text of the search field, without its spaces.
fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
