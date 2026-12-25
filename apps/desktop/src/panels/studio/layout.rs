// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/layout.rs — the vertical budget of the studio.
//!
//! The studio is built for a window of 1360 x 840 pixels.  This module
//! holds the budget of the height of that window: every part of the
//! studio has its share, and the sum of the shares stays inside the
//! panel of the window.  The quick library therefore stands above the
//! lower edge of the window, and the DJ never has to scroll to reach
//! it.
//!
//! The heights of the rows of text and of the buttons are estimates:
//! they guard the budget, they do not measure the window.  The budget
//! keeps a margin, so that a label that is a little taller than its
//! estimate still fits.

use super::deck;
use super::quick_library;

/// The height of the window the studio is built for.
pub const DESIGN_WINDOW_HEIGHT: f32 = 840.0;

/// The height of a line of a small label of the interface.
pub const SMALL_TEXT_HEIGHT: f32 = 11.0;

/// The height of a line of a normal label of the interface.
pub const TEXT_HEIGHT: f32 = 15.0;

/// The height of a button whose label carries a word.
pub const BUTTON_HEIGHT: f32 = 24.0;

/// The height of a button whose label carries a short sign.
pub const SMALL_BUTTON_HEIGHT: f32 = 21.0;

/// The height of the strip of the phase waveform.
///
/// The strip carries its canvas and the padding of its frame.
pub fn phase_strip_height() -> f32 {
    super::PHASE_STRIP_HEIGHT + super::PHASE_STRIP_PADDING * 2.0
}

/// The height of the row of the decks.
///
/// The row takes the height of its content: a deck is never cut, and the
/// mixer keeps its panic mute.  The budget of the row is the taller of
/// its two cards — the card of a deck and the column of the mixer — plus
/// the band that belongs to the scrollbar of the row.
///
/// The row scrolls sideways only: the wheel of the mouse moves the studio
/// and not the row, so nothing of a deck is ever cut away (Wave 50).
pub fn decks_row_height() -> f32 {
    let cards = if deck::DECK_CARD_HEIGHT > super::mixer::MIXER_COLUMN_HEIGHT {
        deck::DECK_CARD_HEIGHT
    } else {
        super::mixer::MIXER_COLUMN_HEIGHT
    };

    cards + super::decks_row::DECKS_SCROLLBAR_BAND
}

/// The height of the row of the tabs of the studio.
pub fn drawer_bar_height() -> f32 {
    BUTTON_HEIGHT
}

/// The height of the quick library.
///
/// The quick library stands compact by default, so that the studio fits
/// into the window of 840 pixels without a scroll.  The expanded quick
/// library is the one the DJ asks for: the studio grows with it and
/// scrolls, and the decks stay at the top of the studio.
pub fn quick_library_height(expanded: bool) -> f32 {
    quick_library::height(expanded)
}

/// The height of the studio.
///
/// The studio is the sum of its parts and of the gaps between them.
pub fn studio_height(expanded: bool) -> f32 {
    phase_strip_height()
        + decks_row_height()
        + drawer_bar_height()
        + quick_library_height(expanded)
        + super::STUDIO_SPACING * super::STUDIO_GAPS
}

/// The height the studio may take inside the panel of the window.
///
/// The window spends its height on its own frame, on its toolbar and on
/// the padding of the panel; the rest belongs to the studio.
pub fn panel_height() -> f32 {
    DESIGN_WINDOW_HEIGHT
        - crate::view::WINDOW_PADDING * 2.0
        - crate::view::TOOLBAR_HEIGHT
        - crate::view::PANEL_SPACING
        - crate::view::PANEL_PADDING * 2.0
}

/// The height of the tempo strip, the column of the platter and the
/// channel strip.
///
/// The performance row of a deck is as high as the tallest of its three
/// parts; the parts are built to fit into that row.
#[cfg(test)]
pub fn performance_height() -> f32 {
    deck::PERFORMANCE_HEIGHT
}

/// The heights of the parts of the performance row, for the tests.
#[cfg(test)]
pub fn strip_heights() -> (f32, f32, f32) {
    (
        super::deck::tempo::TEMPO_STRIP_HEIGHT,
        deck::PLATTER_COLUMN_HEIGHT,
        super::deck::channel::CHANNEL_STRIP_HEIGHT,
    )
}
