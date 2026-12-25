// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/library.rs — the track list, the search field and the import.
//!
//! The panel shows the real content of the library: the tracks that were
//! read from the database, the result of the last scan and the state of
//! the database.
//!
//! The panel is a frame around three parts:
//!
//!   * `library/actions.rs` — the search field, the actions of the
//!     library, the filter of the keys and the report of the scan,
//!   * `library/rows.rs` — the table of the tracks,
//!   * the crates of the user, which the panels of the library share
//!     with the smart crates.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{column, container, scrollable};
use iced::{Element, Length};

use crate::app::library_scroll::{self, ListViewport, TrackList};
use crate::app::{AppState, Message};
use crate::panels::library_manual_crates;
use crate::panels::library_smart_crates;
use crate::theme;

mod actions;
mod rows;

pub(crate) use rows::played_badge;

/// The library panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let search = actions::search_bar(state);

    let action_row = actions::actions_row(state);

    let harmonic = actions::harmonic_filter_row(state);

    let report = actions::scan_report(state);

    // The music folders of the library: the DJ adds a folder with the
    // native dialog of the system and takes a folder out again.
    let folders = crate::panels::music_folders::folders_row(state);

    // The manual crates of the user come first: they are the crates the
    // user filled by hand.  The smart crates follow.
    let mut crate_column = column![
        library_manual_crates::crate_row(state),
        library_smart_crates::crate_chips(state),
    ]
    .spacing(6)
    .width(Length::Fill);

    if let Some(hint) = library_manual_crates::crate_hint(state) {
        crate_column = crate_column.push(hint);
    }

    if let Some(hint) = library_smart_crates::crate_hint(state) {
        crate_column = crate_column.push(hint);
    }

    let crates = container(crate_column.push(library_smart_crates::tempo_inputs(state)))
        .padding(8)
        .style(theme::toolbar_style())
        .width(Length::Fill);

    let table = if state.visible_tracks.is_empty() {
        rows::empty_notice(state)
    } else {
        scrollable(rows::track_table(state))
            .id(library_scroll::library_id())
            .on_scroll(|viewport| {
                Message::TrackListViewport(TrackList::Library, ListViewport::of(&viewport))
            })
            .height(Length::Fill)
            .style(theme::scrollable_style())
            .into()
    };

    column![search, crates, action_row, folders, harmonic, report, table]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
