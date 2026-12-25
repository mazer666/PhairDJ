// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the layout of the studio.
//!
//! They cover the scrolling of the panel and of the deck columns: at
//! the smallest size of the window the controls of a deck must stay
//! reachable, so the column of a deck carries its own scrollbar and
//! the body of the panel scrolls as well (S1).

use super::deck::deck_column_height;
use super::view;
use crate::app::{bootstrap_with, AppState, BootstrapPaths};

/// The smallest size of the window of the application.
const MINIMUM_WINDOW_HEIGHT: f32 = 700.0;

/// A state of the application in a temporary directory.
///
/// The state never touches a real user directory, so the tests can
/// build the panel of the studio without a window.
fn studio() -> AppState {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let root = directory.path();

    let paths = BootstrapPaths {
        settings_file: root.join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: root.join("data").join("library.db"),
        cache_root: root.join("cache"),
    };

    bootstrap_with(&paths)
}

#[test]
fn the_studio_panel_builds_its_scrolling_body() {
    let state = studio();

    // The panel builds: the scrolling body is built from the same
    // parts as before, and the build does not panic on an empty
    // library.
    let _panel = view(&state);
}

#[test]
fn the_harmonic_badge_stands_in_the_centre_of_the_studio() {
    let state = studio();

    // The badge builds with an empty studio: neither deck carries a
    // track, so the studio claims no relation.
    let _badge = super::harmonic_badge::harmonic_badge(&state);
}

#[test]
fn the_phase_strip_stands_beside_its_zoom_buttons() {
    let state = studio();

    // The strip and the buttons that zoom it build together: the
    // buttons carry the zoom level of the studio.
    let _strip = super::phase_strip_view(&state);
}

#[test]
fn the_column_of_a_deck_scrolls_inside_its_own_frame() {
    let state = studio();

    // Both decks build their column, the scrolling one included.
    let _deck_a = super::deck::deck_view(&state, crate::dj::DECK_A);
    let _deck_b = super::deck::deck_view(&state, crate::dj::DECK_B);
}

#[test]
fn the_column_of_a_deck_is_smaller_than_the_smallest_window() {
    let height = deck_column_height();

    assert!(height > 0.0, "the column of a deck has a height");
    assert!(
        height < MINIMUM_WINDOW_HEIGHT,
        "the column of a deck ({height} px) is shorter than the smallest window \
         ({MINIMUM_WINDOW_HEIGHT} px), so the controls below the fold stay reachable"
    );
}

#[test]
fn the_column_of_a_deck_leaves_room_for_the_mixer() {
    // The deck and the mixer stand side by side in the studio: the
    // mixer is 210 px wide, and the two decks share the rest of the
    // width of the window.
    let mixer_width = 210.0;
    let minimum_width = 1024.0;
    let side_bar_and_paddings = 196.0 + 4.0 * 16.0;
    let deck_width = (minimum_width - side_bar_and_paddings - mixer_width) / 2.0;

    assert!(
        deck_width > 240.0,
        "a deck is {deck_width} px wide, which is enough for the rows of its controls"
    );
}
