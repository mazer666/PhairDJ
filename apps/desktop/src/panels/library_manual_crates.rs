// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/library_manual_crates.rs — the manual crates of the library.
//!
//! The row carries the manual crates of the user: the chip of "All", the
//! chip of every crate with a delete button, and the field that writes
//! a new crate.  The manual crates sit next to the smart crates — both
//! are crates, only the way they are filled differs.
//!
//! The colours come from the token set of the `theme` module.

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use phairdj_library::ManualCrate;

use crate::app::{AppState, Message};
use crate::theme::{self, TOKENS};

/// The width of the delete button of a crate.
const DELETE_WIDTH: f32 = 24.0;

/// The width of the field that names a new crate.
const NAME_WIDTH: f32 = 150.0;

/// The row of the manual crates.
///
/// The row scrolls sideways: a library with many crates must not push
/// the buttons of the panel out of the window.
pub fn crate_row(state: &AppState) -> Element<'_, Message> {
    let mut chips: Vec<Element<'_, Message>> = vec![all_tracks_chip(state)];

    for crate_ in &state.manual_crates {
        chips.push(crate_chip(state, crate_));
        chips.push(delete_button(crate_.id));
    }

    let chips = scrollable(row(chips).spacing(6).align_y(Alignment::Center))
        .direction(Direction::Horizontal(Scrollbar::default()))
        .style(theme::scrollable_style());

    row![
        text("Crates").size(11).color(TOKENS.text_muted),
        chips,
        new_crate_field(state),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// The chip that shows every track of the library.
fn all_tracks_chip(state: &AppState) -> Element<'_, Message> {
    let selected = state.selected_manual_crate.is_none();

    button(text("All").size(11))
        .on_press(Message::SelectManualCrate(None))
        .style(theme::chip_button_style(selected))
        .into()
}

/// The chip of one manual crate.
fn crate_chip<'a>(state: &'a AppState, crate_: &'a ManualCrate) -> Element<'a, Message> {
    let selected = state.selected_manual_crate == Some(crate_.id);

    button(text(crate_.name.as_str()).size(11))
        .on_press(Message::SelectManualCrate(Some(crate_.id)))
        .style(theme::chip_button_style(selected))
        .into()
}

/// The button that deletes a manual crate.
fn delete_button(id: i64) -> Element<'static, Message> {
    button(text("x").size(11).color(TOKENS.text_muted))
        .on_press(Message::DeleteManualCrate(id))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(DELETE_WIDTH))
        .into()
}

/// The field and the button that write a new crate.
fn new_crate_field(state: &AppState) -> Element<'_, Message> {
    let field = text_input(
        "Name of the new crate",
        state.manual_crate_name_input.as_str(),
    )
    .on_input(Message::ManualCrateNameChanged)
    .style(theme::text_input_style())
    .width(Length::Fixed(NAME_WIDTH));

    let write = button(text("+ New Crate").size(11))
        .on_press(Message::CreateManualCrate)
        .style(theme::secondary_button_style());

    row![field, write].spacing(6).into()
}

/// The hint that names the crate the list is filtered by.
///
/// The hint is quiet when no crate is chosen: the chip of "All" says
/// enough then.
pub fn crate_hint(state: &AppState) -> Option<Element<'_, Message>> {
    let crate_ = state.selected_manual_crate()?;
    let members = state
        .manual_crate_members
        .get(&crate_.id)
        .map(|members| members.len())
        .unwrap_or(0);

    Some(
        text(format!("{} — {members} track(s) in the crate", crate_.name))
            .size(10)
            .color(TOKENS.text_muted)
            .into(),
    )
}
