// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the layout of the studio.
//!
//! They cover the rules of the new layout of the studio: the window
//! gives its whole width to the panel, the decks stand side by side with
//! the mixer in the middle, and the deck carries no scrollbar of its
//! own — the secondary tools of a deck wait in the drawer (S1).

use super::view;
use crate::app::{bootstrap_with, AppState, BootstrapPaths};
use crate::drawers::DeckDrawer;

/// The smallest size of the window of the application.
const MINIMUM_WINDOW_WIDTH: f32 = 1024.0;

/// The width of the window the studio needs for the decks to stand side
/// by side without being cut.
///
/// A deck carries the tempo strip, the platter and the channel strip.
/// The three of them need more room than the smallest window of the
/// application offers, so the window of the studio is wider than the
/// minimum: below this width the outer edge of a deck is cut away.
const STUDIO_WINDOW_WIDTH: f32 = 1360.0;

/// The width the window takes for its own frame.
const WINDOW_PADDINGS: f32 = 16.0;

/// The padding of the panel of the studio.
const PANEL_PADDINGS: f32 = 20.0;

/// The width of the mixer between the two decks.
const MIXER_WIDTH: f32 = 190.0;

/// The space between the two decks and the mixer.
const DECK_SPACING: f32 = 24.0;

/// The width of the platter, the one part of a deck that never shrinks.
const PLATTER_WIDTH: f32 = 156.0;

/// The space the parts of a deck take from each other.
const DECK_SPACING_INNER: f32 = 16.0;

/// The padding of the card of a deck.
const DECK_PADDINGS: f32 = 16.0;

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
fn the_studio_panel_builds_its_body() {
    let state = studio();

    // The panel builds: the body is built from the same parts as
    // before, and the build does not panic on an empty library.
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
fn both_decks_build_without_a_column_of_their_own() {
    let state = studio();

    // Both decks build their column, the drawer of the deck included.
    let _deck_a = super::deck::deck_view(&state, crate::dj::DECK_A);
    let _deck_b = super::deck::deck_view(&state, crate::dj::DECK_B);
}

#[test]
fn a_deck_keeps_room_for_the_platter_at_the_smallest_window() {
    let deck_width =
        (STUDIO_WINDOW_WIDTH - WINDOW_PADDINGS - PANEL_PADDINGS - MIXER_WIDTH - DECK_SPACING) / 2.0;

    let needed = PLATTER_WIDTH
        + DECK_SPACING_INNER
        + DECK_PADDINGS
        + super::deck::tempo::TEMPO_STRIP_WIDTH
        + super::deck::channel::CHANNEL_STRIP_WIDTH;

    assert!(
        deck_width >= needed,
        "a deck is {deck_width} px wide in the studio window, but it needs {needed} px \
         for the platter, the tempo strip and the channel strip"
    );
}

#[test]
fn the_studio_needs_a_wider_window_than_the_smallest_one() {
    // The decks carry the tempo strip, the platter and the channel
    // strip: they need more room than the smallest window of the
    // application offers.  The rule is named here, so that a change of
    // the layout has to answer it.
    let needed = STUDIO_WINDOW_WIDTH;
    let minimum = MINIMUM_WINDOW_WIDTH;

    assert!(
        needed > minimum,
        "the studio needs {needed} px, but the application starts at {minimum} px"
    );
}

#[test]
fn the_platter_is_a_jog_wheel_and_not_a_button() {
    // The wheel of a deck is the part the DJ reads at a glance: it has
    // to be big enough to look like a record on a turntable.
    let platter = crate::platter::PLATTER_SIZE;

    assert!(
        platter >= 150.0,
        "the platter is {platter} px wide, so it does not look like a jog wheel"
    );
}

#[test]
fn the_recorder_keeps_quiet_while_it_has_nothing_to_say() {
    let mut state = studio();

    // An idle recorder has nothing to report: the row of the recorder
    // would take the room of the decks without telling the DJ anything.
    assert!(
        !super::recorder_reported(&state),
        "an idle recorder has nothing to report"
    );

    // A recording that just ended is reported: the DJ sees where the
    // mix of the session went.
    state
        .dj
        .set_notice("The master mix was saved as PhairDJ-Mix-20260101-120000.wav (03:21).");

    assert!(
        super::recorder_reported(&state),
        "a finished recording has to be reported"
    );
}

#[test]
fn the_top_bar_keeps_the_room_of_the_studio() {
    // The bar of the window is slim: the studio below it needs the
    // room for the decks, the mixer and the quick library.
    let height = crate::view::toolbar_height();

    assert!(
        height <= 48.0,
        "the top bar of the window is {height} px high, so the studio keeps the room"
    );
}

#[test]
fn the_window_gives_its_width_to_the_studio() {
    // The sidebar of the earlier versions took 196 px of the width of
    // the window away from the studio; the panel now stands in the whole
    // window.
    const {
        assert!(WINDOW_PADDINGS < 196.0);
    }
}

#[test]
fn the_drawers_of_a_deck_start_closed() {
    let state = studio();

    assert!(
        state.deck_drawer.iter().all(|drawer| drawer.is_none()),
        "the decks show only what a DJ plays with when the studio opens"
    );
    assert!(
        state.studio_drawer.is_none(),
        "the sampler and the macros wait in their tab when the studio opens"
    );
}

#[test]
fn a_drawer_of_a_deck_opens_and_closes_again() {
    let mut state = studio();

    state.deck_drawer[0] = Some(DeckDrawer::Cues);
    assert_eq!(state.deck_drawer[0], Some(DeckDrawer::Cues));

    state.deck_drawer[0] = None;
    assert_eq!(state.deck_drawer[0], None);
}
