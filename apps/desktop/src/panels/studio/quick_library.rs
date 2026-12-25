// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/quick_library.rs — the compact library of the studio.
//!
//! The quick library stands in the lower half of the studio and is split
//! in two, the way a DJ table is:
//!
//!   * the left side is the crate column: **All Tracks**, the smart
//!     crates, the manual crates, the field that writes a new crate and
//!     the switch of the harmonic filter,
//!   * the right side is the track table: the search field, the count
//!     of the tracks and the row of every track with its key, its
//!     preview and its load buttons.
//!
//! The quick library carries the same search field as the library
//! panel, so the search of the studio and the search of the library are
//! the same search.  Every track has a button for each deck, so a track
//! can be loaded straight into deck A or deck B, and a button that
//! loads onto the deck that has the focus.

use std::path::PathBuf;

use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};

use phairdj_library::Track;

use crate::app::{AppState, Message};
use crate::camelot;
use crate::dj::{DjMessage, LoadedTrack, LoudnessMeasurement, DECK_A, DECK_B};
use crate::model;
use crate::panels::labels::{label_padding, one_line};
use crate::theme::{self, TOKENS};

/// How many tracks the quick library of the studio shows.
const QUICK_TRACK_LIMIT: usize = 60;

/// The width of the crate column beside the track table.
const SIDEBAR_WIDTH: f32 = 210.0;

/// The height of the table of the tracks.
const TABLE_HEIGHT: f32 = 180.0;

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

/// The width of the button that deletes a crate.
const DELETE_WIDTH: f32 = 22.0;

/// The compact library at the bottom of the studio.
pub(super) fn quick_library(state: &AppState) -> Element<'_, Message> {
    let table = column![track_search_row(state), track_table(state)]
        .spacing(6)
        .width(Length::Fill);

    row![crate_sidebar(state), table]
        .spacing(10)
        .align_y(Alignment::Start)
        .width(Length::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// The crate column
// ---------------------------------------------------------------------------

/// The crate column beside the track table.
///
/// The column carries every way to narrow the table down: the crates of
/// the library and the harmonic filter.  The crates of the user and the
/// crates that ship with the application stand in the same column, but
/// under their own heading, so the DJ sees which kind of crate he
/// chooses.
fn crate_sidebar(state: &AppState) -> Element<'_, Message> {
    let body = column![
        text("LIBRARY").size(11).color(TOKENS.text_muted),
        all_tracks_button(state),
        smart_crates(state),
        manual_crates(state),
        new_crate_field(state),
        harmonic_filter_chip(state),
        text("P1 … P4 load the file of a track into a pad of the sampler.")
            .size(10)
            .color(TOKENS.text_subtle),
    ]
    .spacing(6)
    .align_x(Alignment::Start);

    container(body)
        .padding(8)
        .style(theme::toolbar_style())
        .width(Length::Fixed(SIDEBAR_WIDTH))
        .into()
}

/// The button that shows every track of the library.
///
/// The button takes the smart crate filter away.  The manual crates
/// stand beside it as a filter of their own; the entry **All** of the
/// manual crates takes that one away.
fn all_tracks_button(state: &AppState) -> Element<'_, Message> {
    let selected = state.selected_smart_crate.is_none() && state.selected_manual_crate.is_none();

    button(one_line("All Tracks").size(11))
        .on_press(Message::SelectSmartCrate(None))
        .style(theme::chip_button_style(selected))
        .padding(label_padding())
        .width(Length::Fill)
        .into()
}

/// The smart crates of the library.
///
/// The crates that ship with the application do not carry a delete
/// button: they are a starting point and not a part of the library of
/// the user.
fn smart_crates(state: &AppState) -> Element<'_, Message> {
    let mut items: Vec<Element<'_, Message>> = vec![section_label("SMART CRATES")];

    for crate_ in &state.smart_crates {
        items.push(crate_row(
            crate_.name.as_str(),
            state.selected_smart_crate == Some(crate_.id),
            Message::SelectSmartCrate(Some(crate_.id)),
            if crate_.is_default {
                None
            } else {
                Some(Message::DeleteSmartCrate(crate_.id))
            },
        ));
    }

    items.push(
        button(one_line("+ Save Crate").size(10))
            .on_press(Message::SaveSmartCrate)
            .style(theme::secondary_button_style())
            .padding(label_padding())
            .width(Length::Fill)
            .into(),
    );

    column(items).spacing(4).into()
}

/// The manual crates of the user.
///
/// The crates of the user are filled by hand, so they carry a delete
/// button.  The entry **All** takes the filter of the manual crates
/// away.
fn manual_crates(state: &AppState) -> Element<'_, Message> {
    let mut items: Vec<Element<'_, Message>> = vec![section_label("MANUAL CRATES")];

    let all_selected = state.selected_manual_crate.is_none();

    items.push(
        button(one_line("All").size(10))
            .on_press(Message::SelectManualCrate(None))
            .style(theme::chip_button_style(all_selected))
            .padding(label_padding())
            .width(Length::Fill)
            .into(),
    );

    for crate_ in &state.manual_crates {
        items.push(crate_row(
            crate_.name.as_str(),
            state.selected_manual_crate == Some(crate_.id),
            Message::SelectManualCrate(Some(crate_.id)),
            Some(Message::DeleteManualCrate(crate_.id)),
        ));
    }

    column(items).spacing(4).into()
}

/// The row of one crate: the name of the crate and its delete button.
///
/// The name of the crate chooses it; the delete button takes it away.
/// The two kinds of crate are chosen by different messages, so the row
/// takes the message of its kind.
fn crate_row(
    name: &str,
    selected: bool,
    choose: Message,
    delete: Option<Message>,
) -> Element<'_, Message> {
    let chip = button(one_line(name).size(10))
        .on_press(choose)
        .style(theme::chip_button_style(selected))
        .padding(label_padding())
        .width(Length::Fill);

    let Some(delete) = delete else {
        return chip.into();
    };

    // The delete button of a crate of the user.  The crates that ship
    // with the application do not carry one: they are a starting point.
    let delete_button = button(one_line("x").size(10).color(TOKENS.text_muted))
        .on_press(delete)
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fixed(DELETE_WIDTH));

    row![chip, delete_button].spacing(2).into()
}

/// The heading of a part of the crate column.
fn section_label(caption: &str) -> Element<'static, Message> {
    text(caption.to_string())
        .size(9)
        .color(TOKENS.text_subtle)
        .into()
}

/// The field and the button that write a new manual crate.
fn new_crate_field(state: &AppState) -> Element<'_, Message> {
    let field = text_input(
        "Name of the new crate",
        state.manual_crate_name_input.as_str(),
    )
    .on_input(Message::ManualCrateNameChanged)
    .style(theme::text_input_style())
    .width(Length::Fill);

    let write = button(one_line("+ Crate").size(10))
        .on_press(Message::CreateManualCrate)
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fixed(64.0));

    column![field, write].spacing(4).into()
}

// ---------------------------------------------------------------------------
// The track table
// ---------------------------------------------------------------------------

/// The row of the search field of the quick library.
///
/// The clear button only exists when there is something to clear: an
/// empty search field needs no button.
fn track_search_row(state: &AppState) -> Element<'_, Message> {
    let mut widgets: Vec<Element<'_, Message>> = vec![
        text("Search").size(11).color(TOKENS.text_muted).into(),
        text_input("Title, artist or album", state.filter_text.as_str())
            .on_input(Message::FilterChanged)
            .style(theme::text_input_style())
            .width(Length::Fill)
            .into(),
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

    widgets.push(
        text(format!(
            "{} of {} track(s)",
            state.visible_tracks.len(),
            state.track_count
        ))
        .size(11)
        .color(TOKENS.text_muted)
        .into(),
    );

    row(widgets).spacing(8).align_y(Alignment::Center).into()
}

/// The table of the tracks of the quick library.
fn track_table(state: &AppState) -> Element<'_, Message> {
    if state.visible_tracks.is_empty() {
        return container(
            text(model::empty_library_notice())
                .size(12)
                .color(TOKENS.text_muted),
        )
        .padding(16)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into();
    }

    let mut rows: Vec<Element<'_, Message>> = vec![table_header()];

    for track in shown_tracks(state) {
        rows.push(quick_track_row(state, track));
    }

    container(scrollable(column(rows).spacing(2)).height(Length::Fixed(TABLE_HEIGHT)))
        .padding(8)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into()
}

/// The head of the table of the quick library.
///
/// The head names the columns of the table, so the DJ reads the row of a
/// track without guessing what a number stands for.  The head carries
/// the same widths as the rows, so the columns stand under each other.
fn table_header() -> Element<'static, Message> {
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
    .align_y(Alignment::Center)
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
pub(crate) fn shown_tracks(state: &AppState) -> &[Track] {
    let limit = state.visible_tracks.len().min(QUICK_TRACK_LIMIT);
    &state.visible_tracks[..limit]
}

/// One track of the quick library, with a button for each deck.
///
/// The key of the track is shown as the badge of the Camelot wheel.  A
/// track whose key fits harmonically to one of the decks wears the
/// badge of a good state, so the DJ finds the tracks that go with what
/// is playing.
fn quick_track_row<'a>(state: &'a AppState, track: &Track) -> Element<'a, Message> {
    let loaded = LoadedTrack {
        path: PathBuf::from(track.path.clone()),
        title: model::track_title(track),
        artist: model::track_artist(track),
        bpm: track.bpm,
        key: track.key.clone(),
        track_id: Some(track.id),
        content_hash: track.content_hash.clone(),
        loudness: LoudnessMeasurement::new(
            track.loudness_lufs,
            track.peak_dbfs,
            track.true_peak_dbfs,
        ),
    };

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

    // The four buttons load the file of the track into a pad of the
    // performance sampler.
    let pads = crate::panels::sampler_pads::pad_buttons(&track.path);

    row![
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
    .width(Length::Fill)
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

/// The chip that switches the harmonic filter on and off.
///
/// The filter needs a reference: without a key on one of the decks it
/// could not decide which tracks fit.  The chip then stays quiet and
/// says why.
fn harmonic_filter_chip(state: &AppState) -> Element<'_, Message> {
    let available = !state.dj.deck_keys().is_empty();
    let label = if state.harmonic_filter {
        "Harmonic MATCH"
    } else {
        "Harmonic"
    };

    let chip =
        button(one_line(label).size(10)).style(theme::chip_button_style(state.harmonic_filter));
    let chip = if available {
        chip.on_press(Message::ToggleHarmonicFilter)
    } else {
        chip
    };

    let hint = if available {
        "Only the tracks that fit to the keys on the decks."
    } else {
        "Load a track with a known key onto a deck to filter by key."
    };

    column![chip, text(hint).size(9).color(TOKENS.text_muted)]
        .spacing(4)
        .into()
}
