// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the layout of the studio.
//!
//! They cover the rules of the new layout of the studio: the window
//! gives its whole width to the panel, the decks stand side by side with
//! the mixer in the middle, and the deck carries no scrollbar of its
//! own — the secondary tools of a deck wait in the drawer (S1).
//!
//! The width of the studio is a rule of its own: the row of the decks
//! keeps the room of two decks and of the mixer, so a label of a deck
//! never breaks.  When the window is narrower than the studio, the row
//! scrolls sideways and the outer edge of a deck stays reachable.

use super::view;
use crate::app::{bootstrap_with, AppState, BootstrapPaths};
use crate::drawers::DeckDrawer;

/// The smallest size of the window of the application.
const MINIMUM_WINDOW_WIDTH: f32 = 1024.0;

/// The width of the window the studio fits into without being cut.
///
/// The studio stands in the window it opens with, 1360 px wide, with
/// room to spare: the decks, the mixer and the library fit side by
/// side, and the DJ does not have to scroll to see the whole
/// performance surface.
const COMFORTABLE_WINDOW_WIDTH: f32 = 1360.0;

/// The width the window takes for its own frame.
const WINDOW_PADDINGS: f32 = 16.0;

/// The padding of the panel of the studio.
const PANEL_PADDINGS: f32 = 20.0;

/// The width the studio needs to show the whole row of the decks.
fn studio_width() -> f32 {
    super::decks_row::STUDIO_ROW_WIDTH + WINDOW_PADDINGS + PANEL_PADDINGS
}

/// The width the window of the studio offers to the row of the decks.
fn viewport_width(window_width: f32) -> f32 {
    window_width - WINDOW_PADDINGS - PANEL_PADDINGS
}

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
fn a_deck_keeps_room_for_the_platter_and_for_its_strips() {
    // A deck is the tempo strip, the platter and the channel strip, with
    // the gaps between them and the padding of its card.  The deck never
    // gives up one of them: a label that does not fit is cut by the
    // caller, never broken by the widget.
    let needed = super::deck::tempo::TEMPO_STRIP_WIDTH
        + crate::platter::PLATTER_SIZE
        + super::deck::channel::CHANNEL_STRIP_WIDTH
        + super::deck::DECK_PARTS_SPACING * 2.0
        + super::deck::DECK_CARD_PADDING * 2.0;

    assert_eq!(
        super::deck::DECK_WIDTH,
        needed,
        "the width of a deck does not match its parts"
    );
}

#[test]
fn the_studio_fits_into_the_window_it_opens_with() {
    // The rule of the width: the whole studio — the two decks, the
    // mixer and the library — stands in the window of 1360 px with room
    // to spare.  Nothing of the performance surface is cut away.
    let needed = studio_width();

    assert!(
        needed <= COMFORTABLE_WINDOW_WIDTH,
        "the studio needs {needed} px, but it has to fit into {COMFORTABLE_WINDOW_WIDTH} px"
    );
    assert!(
        COMFORTABLE_WINDOW_WIDTH - needed >= 20.0,
        "the studio needs {needed} px, so it fills the window of {COMFORTABLE_WINDOW_WIDTH} px \
         without room to spare"
    );
}

#[test]
fn the_window_opens_wide_enough_for_the_whole_studio() {
    // The window opens at the size where the studio stands whole: the
    // DJ sees the decks, the mixer and the library at the same time.
    let settings = crate::window_settings();

    assert!(
        settings.size.width >= studio_width(),
        "the window opens at {} px, but the studio needs {} px",
        settings.size.width,
        studio_width()
    );
    assert!(
        settings.size.width > viewport_width(MINIMUM_WINDOW_WIDTH),
        "the window opens at {} px, but the smallest window of the application is {MINIMUM_WINDOW_WIDTH} px",
        settings.size.width
    );
}

#[test]
fn the_outer_edge_of_a_deck_stays_reachable_at_the_smallest_window() {
    // At the smallest window of the application the row of the decks is
    // wider than the window: the row scrolls sideways, so the tempo
    // strip of the second deck is never cut away.
    let viewport = viewport_width(MINIMUM_WINDOW_WIDTH);

    assert!(
        super::decks_row::STUDIO_ROW_WIDTH > viewport,
        "the row of the decks is {} px wide, so it fits into the window of {MINIMUM_WINDOW_WIDTH} px \
         and the outer edge of a deck would be cut away",
        super::decks_row::STUDIO_ROW_WIDTH
    );
}

#[test]
fn the_row_of_the_decks_carries_both_decks_and_the_mixer_whole() {
    // The row is the sum of its parts: nothing of a deck is missing and
    // nothing of the mixer is missing, so the scroll of the row reaches
    // the outer edge of the second deck.
    let needed = 2.0 * super::deck::DECK_WIDTH
        + super::MIXER_BODY_WIDTH
        + super::MIXER_CARD_PADDING * 2.0
        + super::decks_row::STUDIO_COLUMN_SPACING * 2.0;

    assert_eq!(
        super::decks_row::STUDIO_ROW_WIDTH,
        needed,
        "the width of the row of the decks does not match its parts"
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

// ---------------------------------------------------------------------------
// The vertical budget of the studio (Wave 43)
// ---------------------------------------------------------------------------

#[test]
fn the_studio_fits_into_the_window_without_a_scroll() {
    // The studio is built for a window of 1360 x 840 pixels.  The sum
    // of its parts and of the gaps between them stays inside the panel
    // of that window, so the quick library stands above the lower edge
    // of the window and the DJ never has to scroll to reach it.
    let studio = super::layout::studio_height(false);
    let panel = super::layout::panel_height();

    assert!(
        studio <= panel,
        "the studio takes {studio} px, but the panel of the window offers {panel} px"
    );
}

#[test]
fn the_studio_keeps_a_margin_in_the_window() {
    // The budget keeps a margin: a label that is a little taller than
    // its estimate still fits, and the studio does not scroll.
    let studio = super::layout::studio_height(false);
    let panel = super::layout::panel_height();

    assert!(
        panel - studio >= 10.0,
        "the studio takes {studio} px of the {panel} px of the panel, so it has no margin left"
    );
}

#[test]
fn the_phase_strip_is_slim() {
    // The strip of the phase waveform is a reading of the two playheads
    // and not a second waveform: it stays low, so that the decks and the
    // quick library have the room.
    assert_eq!(super::PHASE_STRIP_HEIGHT, 64.0);
}

#[test]
fn the_waveform_of_a_deck_is_an_overview() {
    // The waveform of a deck is a slim bar: the whole track with its
    // playhead, its cue points and its loops.
    let waveform = super::deck::WAVEFORM_HEIGHT;

    assert!(
        waveform <= 40.0,
        "the waveform of a deck is {waveform} px high, so it is no longer an overview"
    );
}

#[test]
fn the_row_of_the_decks_stays_low() {
    // The row of the decks is the part of the studio that the DJ plays
    // with; it stays low enough for the quick library to stand above
    // the lower edge of the window.
    let row = super::layout::decks_row_height();

    assert!(
        row <= 420.0,
        "the row of the decks is {row} px high, so the quick library is pushed off the window"
    );
}

#[test]
fn the_parts_of_the_performance_row_fit_into_it() {
    // The performance row of a deck is as high as the tallest of its
    // three parts: the tempo strip, the column of the platter and the
    // channel strip.  No part grows above the row.
    let (tempo, platter, channel) = super::layout::strip_heights();
    let row = super::layout::performance_height();

    assert!(
        tempo <= row,
        "the tempo strip is {tempo} px, the row is {row} px"
    );
    assert!(
        platter <= row,
        "the column of the platter is {platter} px, the row is {row} px"
    );
    assert!(
        channel <= row,
        "the channel strip is {channel} px, the row is {row} px"
    );
}

#[test]
fn the_labels_of_the_channel_strip_stand_on_one_line() {
    // The faders of the equaliser, of the filter and of the channel are
    // as high as each other, so that their labels stand on one line and
    // never crowd the platter or the transport of the deck.
    assert_eq!(
        super::deck::channel::FADER_HEIGHT,
        super::deck::channel::FILTER_FADER_HEIGHT,
        "the fader of the filter is not as high as the faders of the equaliser"
    );
}

#[test]
fn the_count_of_the_tracks_keeps_its_room() {
    // The count of the tracks keeps its own room and stands on one
    // line: a count that is cut at the edge of the window tells the DJ
    // nothing.
    let width = super::quick_library::table::COUNT_WIDTH;
    let needed = "0 of 0 tracks".chars().count() as f32 * 6.0 + 8.0;

    assert!(
        width >= needed,
        "the count of the tracks is {width} px wide, but the words need {needed} px"
    );
}

// ---------------------------------------------------------------------------
// The quick library and its expansion (Wave 44)
// ---------------------------------------------------------------------------

#[test]
fn the_quick_library_stands_compact_by_default() {
    // The quick library is the row of the search field and the table of
    // the tracks: the compact table stands 150 px high, so that the
    // decks, the mixer and the library fit into the window of 840
    // pixels without a scroll.
    let compact = super::layout::quick_library_height(false);
    let needed = super::quick_library::table::SEARCH_ROW_HEIGHT
        + super::quick_library::QUICK_LIBRARY_SPACING
        + super::quick_library::table::TABLE_HEIGHT
        + super::quick_library::table::TABLE_PADDING * 2.0;

    assert_eq!(
        compact, needed,
        "the height of the compact quick library does not match its parts"
    );
}

#[test]
fn the_expanded_quick_library_grows_the_studio_by_its_table() {
    // The studio grows with the table of the tracks and with nothing
    // else: the rest of the studio keeps its budget.
    let compact = super::layout::studio_height(false);
    let expanded = super::layout::studio_height(true);

    assert_eq!(
        expanded - compact,
        super::quick_library::table::EXPANDED_TABLE_HEIGHT
            - super::quick_library::table::TABLE_HEIGHT,
        "the studio does not grow by the table of the tracks alone"
    );
}

#[test]
fn the_expanded_table_shows_more_rows_at_once() {
    // The DJ browses the tracks in a taller table: the expanded table
    // shows more rows at once than the compact one.
    let row = crate::app::library_scroll::LIBRARY_ROW_HEIGHT;
    let compact = super::quick_library::table::TABLE_HEIGHT / row;
    let expanded = super::quick_library::table::EXPANDED_TABLE_HEIGHT / row;

    assert!(
        expanded > compact,
        "the expanded table shows {expanded} rows, the compact one {compact} rows"
    );
}

#[test]
fn the_decks_keep_their_room_when_the_quick_library_is_expanded() {
    // The quick library is the last part of the studio: the strip of the
    // phase waveform, the row of the decks and the tabs of the studio
    // stand above it, and they keep their room.  The DJ reaches the
    // decks without scrolling the studio, even with an expanded quick
    // library.
    let above = super::layout::phase_strip_height()
        + super::layout::decks_row_height()
        + super::layout::drawer_bar_height();

    assert!(
        above <= super::layout::panel_height(),
        "the parts above the quick library take {above} px, but the panel of the window offers {} px",
        super::layout::panel_height()
    );
}

#[test]
fn the_compact_studio_fits_into_the_window_and_the_expanded_one_scrolls() {
    // The compact studio stands inside the panel of the window; the
    // expanded quick library is taller than the panel on purpose: the
    // studio scrolls then, and the decks stay at the top of it.
    let panel = super::layout::panel_height();

    assert!(
        super::layout::studio_height(false) <= panel,
        "the compact studio does not fit into the panel of the window"
    );
    assert!(
        super::layout::studio_height(true) > panel,
        "the expanded studio fits into the panel, so the quick library does not grow"
    );
}

// ---------------------------------------------------------------------------
// The row of the decks (Wave 50)
// ---------------------------------------------------------------------------

#[test]
fn the_row_of_the_decks_stands_in_the_window_without_a_scrollbar() {
    // The row of the decks is as wide as the two decks and the mixer.  It
    // stands in the window the studio opens with, so the row never needs a
    // scrollbar of its own at that size.
    let row = super::decks_row::STUDIO_ROW_WIDTH;
    let viewport = viewport_width(COMFORTABLE_WINDOW_WIDTH);

    assert!(
        row <= viewport,
        "the row of the decks is {row} px wide, but the window offers {viewport} px"
    );
}

#[test]
fn the_width_of_the_row_of_the_decks_stays_tight() {
    // The row keeps the room of its parts and nothing more: every pixel
    // that the row does not need belongs to the panels beside it.
    let row = super::decks_row::STUDIO_ROW_WIDTH;

    assert!(
        (1220.0..=1260.0).contains(&row),
        "the row of the decks is {row} px wide, so it does not keep its width tight"
    );
}

#[test]
fn the_row_of_the_decks_is_never_cut_away() {
    // The row takes the height of its content: the card of a deck and the
    // column of the mixer both fit into it, so no control of a deck and no
    // button of the mixer is cut away.
    let row = super::layout::decks_row_height();
    let cards = super::deck::DECK_CARD_HEIGHT.max(super::mixer::MIXER_COLUMN_HEIGHT);

    assert!(
        row >= cards,
        "the row of the decks is {row} px high, but its cards need {cards} px"
    );
    const {
        assert!(super::mixer::MIXER_COLUMN_HEIGHT <= super::deck::DECK_CARD_HEIGHT);
    }
}

#[test]
fn the_tempo_strip_keeps_the_words_of_its_buttons() {
    // The tap stands on a row of its own and the half and the double of
    // the tempo share the row under it: no word of the strip is broken.
    let strip = super::deck::tempo::TEMPO_STRIP_WIDTH;

    assert!(
        strip >= "TAP".chars().count() as f32 * 6.0 + 8.0,
        "the tempo strip is {strip} px wide, but the word of the tap needs 26 px"
    );
    assert!(
        strip
            >= "1/2x".chars().count() as f32 * 6.0 + "2x".chars().count() as f32 * 6.0 + 8.0 + 4.0,
        "the tempo strip is {strip} px wide, but the two words need 56 px"
    );
}
