// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/quick_library.rs — the compact library of the studio.
//!
//! The quick library stands in the lower half of the studio and is split
//! in two, the way a DJ table is:
//!
//!   * the left side is the crate column, in `quick_library/crates.rs`:
//!     **All Tracks**, the smart crates, the manual crates, the field
//!     that writes a new crate and the switch of the harmonic filter,
//!   * the right side is the track table, in `quick_library/table.rs`:
//!     the search field, the count of the tracks and the row of every
//!     track with its key, its preview and its load buttons.
//!
//! The quick library carries the same search field as the library
//! panel, so the search of the studio and the search of the library are
//! the same search.  Every track has a button for each deck, so a track
//! can be loaded straight into deck A or deck B, and a button that
//! loads onto the deck that has the focus.
//!
//! The two halves live in their own files, so that every file of the
//! quick library stays small enough to be read at once.

use iced::widget::{column, row};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};

mod crates;
pub(crate) mod table;

use crates::crate_sidebar;

/// The height of the quick library.
///
/// The quick library is the row of the search field and the table of the
/// tracks.  The column of the crates stands beside them and never grows
/// higher than the table, so the quick library keeps its height.
///
/// The library stands compact by default: the decks, the mixer and the
/// library fit into the window of 840 pixels without a scroll.  The
/// expanded library is the one the DJ asks for with the pill of the head
/// of the table.
pub(crate) fn height(expanded: bool) -> f32 {
    table::SEARCH_ROW_HEIGHT
        + QUICK_LIBRARY_SPACING
        + table::table_height(expanded)
        + table::TABLE_PADDING * 2.0
}

/// The gap between the search field and the table of the tracks.
pub(crate) const QUICK_LIBRARY_SPACING: f32 = 6.0;

/// The compact library at the bottom of the studio.
pub(super) fn quick_library(state: &AppState) -> Element<'_, Message> {
    let table = column![table::track_search_row(state), table::track_table(state)]
        .spacing(QUICK_LIBRARY_SPACING)
        .width(Length::Fill);

    // The quick library keeps the height of its budget: the column of
    // the crates and the table of the tracks stand beside each other
    // inside it, and the studio keeps the room for the decks.
    row![crate_sidebar(state), table]
        .spacing(10)
        .align_y(Alignment::Start)
        .width(Length::Fill)
        .height(Length::Fixed(height(state.quick_library_expanded)))
        .into()
}
