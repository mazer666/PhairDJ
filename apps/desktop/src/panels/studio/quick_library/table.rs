// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/quick_library/table.rs — the track table of the quick
//! library.
//!
//! The table carries the search field of the studio, the count of the
//! tracks and one row for every track.  A row names the title, the
//! artist, the time, the tempo and the key of the track, and it carries
//! the button of the preview and a button for each deck.
//!
//! The table shows the same tracks as the library panel: a filter that
//! is switched on in the studio narrows the quick library down as well.

use std::path::PathBuf;

use iced::widget::{
    button, column, container, horizontal_space, mouse_area, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};

use phairdj_library::Track;

use crate::app::library_scroll::{self, ListViewport, TrackList, LIBRARY_ROW_HEIGHT};
use crate::app::{AppState, Message, TextField};
use crate::camelot;
use crate::dj::{DjMessage, DECK_A, DECK_B};
use crate::model;
use crate::panels::field;
use crate::panels::labels::{label_padding, one_line};
use crate::theme::{self, TOKENS};

/// The height of the table of the tracks.
///
/// The table is an overview of the library: it shows the tracks that
/// fit into the window of the studio, and the list of the tracks scrolls
/// inside it.
pub(crate) const TABLE_HEIGHT: f32 = 150.0;

/// The height of the table of the tracks when the DJ expands it.
///
/// The expanded table shows more of the list at once: the DJ browses
/// the crates and the tracks without scrolling the table.  The studio
/// grows with the table and scrolls, and the decks stay at the top of
/// it (see `panels/studio/layout.rs`).
pub(crate) const EXPANDED_TABLE_HEIGHT: f32 = 340.0;

/// The height of the table of the tracks for the quick library.
///
/// The table stands compact by default: the decks, the mixer and the
/// library fit into the window of 840 pixels without a scroll.  The
/// expanded table is the one the DJ asks for.
pub(crate) fn table_height(expanded: bool) -> f32 {
    if expanded {
        EXPANDED_TABLE_HEIGHT
    } else {
        TABLE_HEIGHT
    }
}

/// The padding of the frame of the table of the tracks.
pub(crate) const TABLE_PADDING: f32 = 8.0;

/// The height of the row with the search field of the quick library.
pub(crate) const SEARCH_ROW_HEIGHT: f32 = 30.0;

/// The width of the count of the tracks.
///
/// The count keeps its own room, so that it is never cut at the right
/// edge of the window.
pub(crate) const COUNT_WIDTH: f32 = 132.0;

/// The width of the pill that expands the quick library.
pub(crate) const EXPAND_PILL_WIDTH: f32 = 74.0;

/// The width of the column with the artist of a track.
const ARTIST_WIDTH: f32 = 140.0;

/// The width of the column with the time of a track.
const DURATION_WIDTH: f32 = 56.0;

/// The width of the column with the tempo of a track.
const BPM_WIDTH: f32 = 48.0;

/// The width of the column with the key of a track.
const KEY_WIDTH: f32 = 52.0;

/// The width of the column with the button of the preview.
const PREVIEW_WIDTH: f32 = 64.0;

/// The width of the button that loads a track onto deck A.
const LOAD_A_WIDTH: f32 = 30.0;

/// The width of the button that loads a track onto deck B.
const LOAD_B_WIDTH: f32 = 30.0;

/// The width of the button that loads a track onto the focused deck.
const LOAD_FOCUS_WIDTH: f32 = 34.0;

/// The width of the column with the buttons of the sampler pads.
const PAD_COLUMN_WIDTH: f32 = 110.0;

/// The row of the search field of the quick library.
///
/// The clear button only exists when there is something to clear: an
/// empty search field needs no button.
pub(super) fn track_search_row(state: &AppState) -> Element<'_, Message> {
    let mut widgets: Vec<Element<'_, Message>> = vec![
        text("Search").size(11).color(TOKENS.text_muted).into(),
        field::text_field(
            TextField::QuickLibrarySearch,
            text_input("Title, artist or album", state.filter_text.as_str())
                .on_input(Message::FilterChanged)
                .style(theme::text_input_style())
                .width(Length::Fill),
        ),
    ];

    if !state.filter_text.is_empty() {
        widgets.push(
            button(one_line("x").size(11).color(TOKENS.text_muted))
                .on_press(Message::ClearSearch)
                .style(theme::secondary_button_style())
                .padding(label_padding())
                .width(Length::Fixed(24.0))
                .into(),
        );
    }

    // The count of the tracks keeps its own room and stands on one
    // line: a count that is cut at the edge of the window tells the DJ
    // nothing.
    widgets.push(
        one_line(format!(
            "{} of {} tracks",
            state.visible_tracks.len(),
            state.track_count
        ))
        .size(11)
        .color(TOKENS.text_muted)
        .width(Length::Fixed(COUNT_WIDTH))
        .into(),
    );

    // The pill that expands the quick library: the DJ browses the crates
    // and the tracks in a taller table, and closes it again with the
    // same pill.
    widgets.push(expand_pill(state));

    // The row keeps the height of its budget, so that the table of the
    // tracks always starts at the same place.
    row(widgets)
        .spacing(8)
        .align_y(Alignment::Center)
        .height(Length::Fixed(SEARCH_ROW_HEIGHT))
        .into()
}

/// The pill that expands the quick library of the studio.
///
/// The pill says what it does: **EXPAND** makes the table of the tracks
/// taller, **COMPACT** puts it back to its place at the bottom of the
/// studio.
fn expand_pill(state: &AppState) -> Element<'_, Message> {
    let expanded = state.quick_library_expanded;
    let caption = if expanded { "COMPACT" } else { "EXPAND" };

    button(one_line(caption).size(10).color(if expanded {
        TOKENS.text_bright
    } else {
        TOKENS.text_muted
    }))
    .on_press(Message::ToggleQuickLibraryExpanded)
    .style(theme::chip_button_style(expanded))
    .padding(label_padding())
    .width(Length::Fixed(EXPAND_PILL_WIDTH))
    .into()
}

/// The table of the tracks of the quick library.
pub(super) fn track_table(state: &AppState) -> Element<'_, Message> {
    if state.visible_tracks.is_empty() {
        return empty_table(state);
    }

    let mut rows: Vec<Element<'_, Message>> = vec![table_header()];

    for track in shown_tracks(state) {
        rows.push(quick_track_row(state, track));
    }

    container(
        scrollable(column(rows).spacing(0))
            .id(library_scroll::quick_library_id())
            .on_scroll(|viewport| {
                Message::TrackListViewport(TrackList::QuickLibrary, ListViewport::of(&viewport))
            })
            .height(Length::Fixed(table_height(state.quick_library_expanded))),
    )
    .padding(TABLE_PADDING)
    .style(theme::toolbar_style())
    .width(Length::Fill)
    .into()
}

/// The table of a library that has no track yet.
///
/// The table does not only say that the library is empty: it offers the
/// one click that fills it.  A DJ who starts PhairDJ for the first
/// time picks his music folder here, in the studio, and the library is
/// scanned right away (Wave 51).
///
/// A filter that hides every track is another matter: the library has
/// its tracks, and the button would send the DJ on a wrong errand.
fn empty_table(state: &AppState) -> Element<'_, Message> {
    let notice = if state.tracks.is_empty() {
        model::empty_library_notice()
    } else {
        model::empty_filter_notice()
    };

    let mut widgets: Vec<Element<'_, Message>> =
        vec![text(notice).size(12).color(TOKENS.text_muted).into()];

    if state.tracks.is_empty() {
        widgets.push(
            button(text("+ Add Music Folder").size(12))
                .on_press(Message::ChooseMusicFolder)
                .style(theme::primary_button_style())
                .into(),
        );
    }

    container(row(widgets).spacing(10).align_y(Alignment::Center))
        .padding(16)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into()
}

/// The head of the table of the quick library.
///
/// The head names the columns of the table, so the DJ reads the row of a
/// track without guessing what a number stands for.  The head carries
/// the same widths as the rows, so the columns stand under each other.
///
/// The head carries the height of a row of a track: it stands above the
/// tracks and scrolls with them, and the arithmetic of the scroll counts
/// it as a row of its own.
fn table_header() -> Element<'static, Message> {
    container(
        row![
            header_cell("Title", Length::Fill),
            header_cell("Artist", Length::Fixed(ARTIST_WIDTH)),
            header_cell("Time", Length::Fixed(DURATION_WIDTH)),
            header_cell("BPM", Length::Fixed(BPM_WIDTH)),
            header_cell("Key", Length::Fixed(KEY_WIDTH)),
            header_cell("Preview", Length::Fixed(PREVIEW_WIDTH)),
            header_cell(
                "Deck",
                Length::Fixed(LOAD_A_WIDTH + LOAD_B_WIDTH + LOAD_FOCUS_WIDTH + 8.0)
            ),
            header_cell("Pads", Length::Fixed(PAD_COLUMN_WIDTH)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(LIBRARY_ROW_HEIGHT))
    .into()
}

/// The head of one column of the table.
fn header_cell(caption: &str, width: Length) -> Element<'static, Message> {
    text(caption.to_string())
        .size(10)
        .color(TOKENS.text_muted)
        .width(width)
        .into()
}

/// The tracks the quick library shows.
///
/// The list is the filtered list of the library: the quick library
/// shows the same tracks as the library panel, so a filter that is
/// switched on in the studio narrows the quick library down as well.
///
/// The number of tracks is the limit of the settings of the user: the
/// quick library is the list next to the decks, and the panel of the
/// library shows every track.
pub(crate) fn shown_tracks(state: &AppState) -> &[Track] {
    let limit = state
        .visible_tracks
        .len()
        .min(state.settings.ui.quick_library_limit());

    &state.visible_tracks[..limit]
}

/// One track of the quick library, with a button for each deck.
///
/// The key of the track is shown as the badge of the Camelot wheel.  A
/// track whose key fits harmonically to one of the decks wears the
/// badge of a good state, so the DJ finds the tracks that go with what
/// is playing.
fn quick_track_row<'a>(state: &'a AppState, track: &Track) -> Element<'a, Message> {
    let loaded = model::loaded_track(track);

    let load_a = button(one_line("A").size(10).color(TOKENS.deck_a))
        .on_press(Message::Dj(DjMessage::LoadTrack {
            deck: DECK_A,
            track: loaded.clone(),
        }))
        .style(theme::deck_load_button_style(TOKENS.deck_a))
        .padding(label_padding())
        .width(Length::Fixed(LOAD_A_WIDTH));

    let load_b = button(one_line("B").size(10).color(TOKENS.deck_b))
        .on_press(Message::Dj(DjMessage::LoadTrack {
            deck: DECK_B,
            track: loaded.clone(),
        }))
        .style(theme::deck_load_button_style(TOKENS.deck_b))
        .padding(label_padding())
        .width(Length::Fixed(LOAD_B_WIDTH));

    // The button that loads onto the deck that has the focus: the DJ
    // does not have to choose the deck for every track of the list.
    let focused = state.dj.focused_deck() == 1;
    let focus_deck = if focused { DECK_B } else { DECK_A };
    let focus_letter = if focused { "B" } else { "A" };
    let focus_accent = if focused {
        TOKENS.deck_b
    } else {
        TOKENS.deck_a
    };

    let load_focus = button(
        one_line(format!("→{focus_letter}"))
            .size(10)
            .color(focus_accent),
    )
    .on_press(Message::Dj(DjMessage::LoadTrack {
        deck: focus_deck,
        track: loaded.clone(),
    }))
    .style(theme::deck_load_button_style(focus_accent))
    .padding(label_padding())
    .width(Length::Fixed(LOAD_FOCUS_WIDTH));

    let key = key_badge(track, fits_to_a_deck(state, track));

    // The preview of the track on the cue bus: the button of the track
    // that is previewed stops the preview again.
    let previewing = state.dj.previewing_track() == Some(track.id);
    let preview = button(
        one_line(state.dj.preview_button_label(track.id))
            .size(10)
            .color(if previewing {
                TOKENS.background
            } else {
                TOKENS.text_muted
            }),
    )
    .on_press(Message::PreviewTrack {
        track_id: track.id,
        path: PathBuf::from(track.path.clone()),
    })
    .style(theme::toggle_button_style(previewing, TOKENS.accent))
    .padding(label_padding())
    .width(Length::Fixed(PREVIEW_WIDTH));

    // A track that played in this session wears a small badge in front
    // of its title: the DJ sees what he already played without leaving
    // the studio.
    let title = text(model::track_title(track))
        .size(12)
        .color(TOKENS.text_bright)
        .width(Length::Fill);
    let title: Element<'a, Message> = if state.dj.is_played(track.id) {
        row![crate::panels::library::played_badge(), title]
            .spacing(6)
            .width(Length::Fill)
            .into()
    } else {
        title.into()
    };

    // The title of the track is the area the DJ clicks: a single click
    // selects the track, and a double click loads the track onto the
    // deck that has the focus (the way djay Pro does it).  The buttons
    // of the row stay the way they are.
    let title: Element<'a, Message> = mouse_area(title)
        .on_press(Message::TrackRowClicked(track.id))
        .into();

    // The four buttons load the file of the track into a pad of the
    // performance sampler.
    let pads = crate::panels::sampler_pads::pad_buttons(&track.path);

    let content = row![
        title,
        text(model::track_artist(track))
            .size(11)
            .color(TOKENS.text_muted)
            .width(Length::Fixed(ARTIST_WIDTH)),
        text(model::format_duration(track.duration_ms))
            .size(11)
            .color(TOKENS.text)
            .width(Length::Fixed(DURATION_WIDTH)),
        text(model::format_bpm(track.bpm))
            .size(11)
            .color(TOKENS.text)
            .width(Length::Fixed(BPM_WIDTH)),
        key,
        preview,
        load_a,
        load_b,
        load_focus,
        pads,
        horizontal_space(),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    // The row the keyboard moves over stands out: it wears the accent
    // of the interface as its border.  Every row carries the height of
    // a row of the library, so that the scroll of the list is exact.
    if state.selected_track == Some(track.id) {
        return container(content)
            .style(theme::table_row_style(false, false, true))
            .width(Length::Fill)
            .height(Length::Fixed(LIBRARY_ROW_HEIGHT))
            .into();
    }

    container(content)
        .width(Length::Fill)
        .height(Length::Fixed(LIBRARY_ROW_HEIGHT))
        .into()
}

/// The badge of the key of a track.
///
/// The badge of a track that fits harmonically to one of the decks
/// wears the colour of a good state.
fn key_badge(track: &Track, compatible: bool) -> Element<'static, Message> {
    let Some(label) = track.key.as_deref().and_then(camelot::badge) else {
        return container(text("—").size(11).color(TOKENS.text_subtle))
            .width(Length::Fixed(KEY_WIDTH))
            .into();
    };

    if compatible {
        container(text(label).size(10).color(TOKENS.success))
            .padding(3)
            .style(theme::badge_style(theme::StatusBadge::Success))
            .width(Length::Fixed(KEY_WIDTH))
            .into()
    } else {
        container(text(label).size(10).color(TOKENS.text))
            .width(Length::Fixed(KEY_WIDTH))
            .into()
    }
}

/// True when the key of the track fits harmonically to one of the decks.
///
/// The keys on the decks are the reference of the fit; a deck without
/// a known key adds nothing to it.
fn fits_to_a_deck(state: &AppState, track: &Track) -> bool {
    model::track_fits_harmonically(track, &state.dj.deck_keys())
}
