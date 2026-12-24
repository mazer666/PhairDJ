// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/lyrics_tests.rs — the tests of the lyrics panel (LYR-001).
//!
//! The tests cover the window of the line list: the window that follows
//! the song while the deck plays, and the window that shows everything
//! while the deck waits.  The window is the part of the panel that keeps
//! the current line in view without any scrolling, so its bounds are
//! pinned down here.

use super::{centered_window, window_anchor, LINES_AFTER, LINES_BEFORE};

#[test]
fn the_window_holds_the_line_that_is_sung() {
    // A long text: the window is a part of it.
    let window = centered_window(Some(20), 100);

    assert!(
        window.contains(&20),
        "the window {window:?} must hold the line that is sung"
    );
}

#[test]
fn the_window_shows_four_lines_above_and_eight_below() {
    let window = centered_window(Some(20), 100);

    assert_eq!(window, 16..29);
    assert_eq!(window.start, 20 - LINES_BEFORE);
    assert_eq!(window.end, 20 + LINES_AFTER + 1);
}

#[test]
fn the_window_starts_at_the_first_line_when_the_song_begins() {
    // The first lines of a song: there is nothing above them.
    let window = centered_window(Some(0), 100);

    assert_eq!(window, 0..9);
    assert!(window.contains(&0));
}

#[test]
fn the_window_ends_at_the_last_line_when_the_song_ends() {
    // The last lines of a song: there is nothing below them.
    let window = centered_window(Some(99), 100);

    assert_eq!(window, 95..100);
    assert!(window.contains(&99));
}

#[test]
fn the_window_never_leaves_the_text() {
    for active in 0..40 {
        let window = centered_window(Some(active), 40);
        assert!(window.start <= active, "the window {window:?} is too late");
        assert!(window.end <= 40, "the window {window:?} is too long");
        assert!(window.start < window.end, "the window {window:?} is empty");
    }
}

#[test]
fn a_text_without_an_active_line_is_shown_completely() {
    // No line is sung: nothing is cut away.
    let window = centered_window(None, 42);

    assert_eq!(window, 0..42);
}

#[test]
fn an_empty_text_has_an_empty_window() {
    let window = centered_window(None, 0);

    assert_eq!(window, 0..0);
    assert!(window.is_empty());
}

#[test]
fn a_line_outside_of_the_text_is_ignored() {
    // The playhead is behind the text: the whole text is shown.
    let window = centered_window(Some(50), 10);

    assert_eq!(window, 0..10);
}

#[test]
fn a_playing_deck_centres_the_window_on_the_line_that_is_sung() {
    assert_eq!(window_anchor(Some(7), true), Some(7));
}

#[test]
fn a_paused_deck_shows_every_line() {
    // A paused deck has no window: the DJ reads the whole text.
    assert_eq!(window_anchor(Some(7), false), None);
    assert_eq!(window_anchor(None, false), None);
}
