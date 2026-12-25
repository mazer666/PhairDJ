// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/library_scroll_tests.rs — the tests of the scroll of the lists of
//! tracks.
//!
//! The height of a row of a track is a fact of the layout: the rows of
//! the quick library of the studio and the rows of the table of the
//! library panel carry it, and the head of a table counts as a row of
//! its own.  The arithmetic of the scroll therefore knows the height of
//! a row before the list has reported its size for the first time, and
//! the offset it computes is exact.

use super::library_scroll::{
    library_id, measured_page_rows, quick_library_id, ListScroll, ListViewport, HEAD_ROWS,
    LIBRARY_ROW_HEIGHT, MINIMUM_PAGE_ROWS,
};

/// A scroll that knows the size of its list.
///
/// The list of four tracks and a head: five rows of the height of a row
/// of the library, and an area that shows two of them, so that the
/// arithmetic of the scroll can be checked by hand.
fn measured_scroll() -> ListScroll {
    let mut scroll = ListScroll::new();
    scroll.viewport(ListViewport {
        height: 2.0 * LIBRARY_ROW_HEIGHT,
        content_height: 5.0 * LIBRARY_ROW_HEIGHT,
        offset: 0.0,
    });
    scroll.rows(5);
    scroll
}

#[test]
fn the_height_of_a_row_is_the_height_the_library_uses() {
    let scroll = measured_scroll();

    assert_eq!(scroll.row_height(), LIBRARY_ROW_HEIGHT);
}

#[test]
fn a_list_that_was_not_measured_knows_the_height_of_a_row() {
    // The rows of the list carry their height themselves: the
    // arithmetic of the scroll is exact before the first measurement.
    let scroll = ListScroll::new();

    assert_eq!(scroll.row_height(), LIBRARY_ROW_HEIGHT);
}

#[test]
fn the_offset_of_a_row_that_is_in_view_does_not_move_the_list() {
    let scroll = measured_scroll();

    // The head and the first track are in view: the list stays where it
    // is.
    assert_eq!(scroll.offset_for(0), 0.0);
}

#[test]
fn the_offset_of_a_row_below_the_view_scrolls_the_list_to_the_row() {
    let scroll = measured_scroll();

    // The third track lies below the area that shows the rows: the
    // list scrolls until the row is in view, and the offset is a
    // whole number of rows.
    assert_eq!(scroll.offset_for(2), 2.0 * LIBRARY_ROW_HEIGHT);
    assert_eq!(scroll.offset_for(3), 3.0 * LIBRARY_ROW_HEIGHT);
}

#[test]
fn the_offset_of_a_row_above_the_view_scrolls_the_list_to_the_row() {
    let mut scroll = measured_scroll();
    scroll.viewport(ListViewport {
        height: 2.0 * LIBRARY_ROW_HEIGHT,
        content_height: 5.0 * LIBRARY_ROW_HEIGHT,
        offset: 3.0 * LIBRARY_ROW_HEIGHT,
    });

    // The first track lies above the area: the list scrolls back up.
    assert_eq!(scroll.offset_for(0), LIBRARY_ROW_HEIGHT);
}

#[test]
fn the_offset_of_the_last_row_stops_at_the_end_of_the_content() {
    let scroll = measured_scroll();

    // The last track of the list is at the bottom of the content: the
    // list does not scroll further than its end.
    assert_eq!(scroll.offset_for(3), 3.0 * LIBRARY_ROW_HEIGHT);
    assert_eq!(
        scroll.offset_for(4),
        3.0 * LIBRARY_ROW_HEIGHT,
        "the list does not scroll past its own end"
    );
}

#[test]
fn an_empty_list_does_not_move() {
    let mut scroll = ListScroll::new();
    scroll.viewport(ListViewport {
        height: 2.0 * LIBRARY_ROW_HEIGHT,
        content_height: 0.0,
        offset: 0.0,
    });
    scroll.rows(0);

    assert_eq!(scroll.offset_for(0), 0.0);
    assert_eq!(scroll.scroll_target(0), None);
}

#[test]
fn a_list_that_was_not_measured_puts_the_row_at_the_top() {
    let mut scroll = ListScroll::new();
    scroll.rows(5);

    // The height of the area is not known yet: the row goes to the top
    // of the list, which keeps it in view whatever the height is.  The
    // offset is exact: the head of the table is a row of its own.
    assert_eq!(
        scroll.offset_for(2),
        (2 + HEAD_ROWS) as f32 * LIBRARY_ROW_HEIGHT
    );
    assert_eq!(scroll.offset_for(0), LIBRARY_ROW_HEIGHT);
    assert_eq!(scroll.offset_for(4), 5.0 * LIBRARY_ROW_HEIGHT);
}

#[test]
fn a_row_that_is_in_view_does_not_scroll_the_list() {
    let mut scroll = measured_scroll();

    assert_eq!(scroll.scroll_target(0), None);
}

#[test]
fn a_row_below_the_view_scrolls_the_list() {
    let mut scroll = measured_scroll();

    assert_eq!(scroll.scroll_target(2), Some(2.0 * LIBRARY_ROW_HEIGHT));
    // The list moved: the same row does not move it a second time.
    assert_eq!(scroll.scroll_target(2), None);
}

#[test]
fn the_names_of_the_lists_are_stable() {
    // The shell scrolls a list by its name: a name that changes would
    // leave the list behind.
    assert_eq!(quick_library_id(), quick_library_id());
    assert_eq!(library_id(), library_id());
    assert_ne!(quick_library_id(), library_id());
}

// ---------------------------------------------------------------------------
// The page of a list (Wave 44)
// ---------------------------------------------------------------------------

#[test]
fn the_page_of_a_list_is_as_tall_as_the_area_that_shows_the_rows() {
    // The page holds as many rows as the DJ sees at once: a page of a
    // list of ten rows walks ten rows.
    assert_eq!(measured_page_rows(10.0 * LIBRARY_ROW_HEIGHT), 10);
    assert_eq!(measured_page_rows(4.0 * LIBRARY_ROW_HEIGHT), 4);
}

#[test]
fn the_page_of_a_list_holds_the_rows_that_fit_whole() {
    // An area that ends in the middle of a row shows that row only in
    // part: the page counts the rows that fit whole.
    assert_eq!(measured_page_rows(3.5 * LIBRARY_ROW_HEIGHT), 3);
}

#[test]
fn a_list_that_was_not_measured_has_a_page_of_one_row() {
    // The height of the area is not known yet: the page holds one row,
    // so that the page keys still move the selection.
    assert_eq!(measured_page_rows(0.0), MINIMUM_PAGE_ROWS);
}

#[test]
fn an_area_that_is_lower_than_a_row_has_a_page_of_one_row() {
    // An area that is too low for a whole row still holds a row: the
    // page is never empty.
    assert_eq!(measured_page_rows(12.0), MINIMUM_PAGE_ROWS);
    assert_eq!(measured_page_rows(LIBRARY_ROW_HEIGHT), 1);
}

#[test]
fn the_height_of_the_area_of_a_list_is_known_after_the_measurement() {
    let mut scroll = ListScroll::new();

    // A list that was not measured yet has no area: its page is the
    // smallest one there is.
    assert_eq!(scroll.viewport_height(), 0.0);
    assert_eq!(
        measured_page_rows(scroll.viewport_height()),
        MINIMUM_PAGE_ROWS
    );

    scroll.viewport(ListViewport {
        height: 6.0 * LIBRARY_ROW_HEIGHT,
        content_height: 12.0 * LIBRARY_ROW_HEIGHT,
        offset: 0.0,
    });

    // The list reported its area: the page of the list follows it.
    assert_eq!(scroll.viewport_height(), 6.0 * LIBRARY_ROW_HEIGHT);
    assert_eq!(measured_page_rows(scroll.viewport_height()), 6);
}
