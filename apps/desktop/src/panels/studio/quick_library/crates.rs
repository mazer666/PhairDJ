// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/quick_library/crates.rs — the crate column of the quick
//! library.
//!
//! The column carries every way to narrow the table down: the crates of
//! the library and the harmonic filter.  The crates of the user and the
//! crates that ship with the application stand in the same column, but
//! under their own heading, so the DJ sees which kind of crate he
//! chooses.
//!
//! The entry **All Tracks** takes both kinds of crate away: it is the
//! one entry that leads back to every track of the library.

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message, TextField};
use crate::panels::field;
use crate::panels::labels::{label_padding, one_line};
use crate::theme::{self, TOKENS};

/// The width of the crate column beside the track table.
const SIDEBAR_WIDTH: f32 = 210.0;

/// The height of the crate column beside the track table.
///
/// The column never grows higher than the table of the tracks: the
/// crates of the user scroll inside the column, so the quick library of
/// the studio keeps its height and stands above the lower edge of the
/// window.
///
/// The column follows the table: an expanded quick library carries a
/// taller column of the crates.
fn sidebar_height(expanded: bool) -> f32 {
    super::table::table_height(expanded) + super::table::TABLE_PADDING * 2.0
}

/// The width of the button that deletes a crate.
const DELETE_WIDTH: f32 = 22.0;

/// The crate column beside the track table.
pub(super) fn crate_sidebar(state: &AppState) -> Element<'_, Message> {
    let height = sidebar_height(state.quick_library_expanded);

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

    container(scrollable(body).height(Length::Fixed(height)))
        .padding(8)
        .style(theme::toolbar_style())
        .width(Length::Fixed(SIDEBAR_WIDTH))
        .height(Length::Fixed(height))
        .into()
}

/// The button that shows every track of the library.
///
/// The button takes both crate filters away: the smart crate and the
/// manual crate.  The manual crates stand beside it as a filter of
/// their own; the entry **All** of the manual crates takes that one
/// away.
fn all_tracks_button(state: &AppState) -> Element<'_, Message> {
    let selected = state.selected_smart_crate.is_none() && state.selected_manual_crate.is_none();

    button(one_line("All Tracks").size(11))
        .on_press(Message::SelectAllTracks)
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
    let field = field::text_field(
        TextField::ManualCrateName,
        text_input(
            "Name of the new crate",
            state.manual_crate_name_input.as_str(),
        )
        .on_input(Message::ManualCrateNameChanged)
        .style(theme::text_input_style())
        .width(Length::Fill),
    );

    let write = button(one_line("+ Crate").size(10))
        .on_press(Message::CreateManualCrate)
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fixed(64.0));

    column![field, write].spacing(4).into()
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
