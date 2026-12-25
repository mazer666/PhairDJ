// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/library_smart_crates.rs — the crates of the library and the
//! quick tempo filter.
//!
//! The row of the chips carries every smart crate of the library: the
//! chip of "All Tracks", the chip of every crate and a small button
//! that deletes a crate of the user.  The button that saves a crate
//! takes over the filters of the panel, so a crate is written with the
//! tempo and the text the user has chosen.
//!
//! The colours come from the token set of the `theme` module.

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use phairdj_library::SmartCrate;

use crate::app::{AppState, Message, TextField};
use crate::panels::field;
use crate::theme::{self, TOKENS};

/// The width of the delete button of a crate.
const DELETE_WIDTH: f32 = 24.0;

/// The chips of the smart crates.
///
/// The chip of "All Tracks" is chosen when no crate is selected.  A
/// crate of the user carries a delete button; the crates that ship with
/// the application do not, because they are a starting point and not a
/// part of the library of the user.
pub fn crate_chips(state: &AppState) -> Element<'_, Message> {
    let mut chips: Vec<Element<'_, Message>> = vec![all_tracks_chip(state)];

    for crate_ in &state.smart_crates {
        chips.push(crate_chip(state, crate_));

        if !crate_.is_default {
            chips.push(delete_button(crate_.id));
        }
    }

    chips.push(save_button());

    // The row scrolls sideways: a library with many crates must not
    // push the buttons of the panel out of the window.
    scrollable(row(chips).spacing(6).align_y(Alignment::Center))
        .direction(Direction::Horizontal(Scrollbar::default()))
        .style(theme::scrollable_style())
        .into()
}

/// The chip that shows every track of the library.
fn all_tracks_chip(state: &AppState) -> Element<'_, Message> {
    let selected = state.selected_smart_crate.is_none();

    button(text("All Tracks").size(11))
        .on_press(Message::SelectSmartCrate(None))
        .style(theme::chip_button_style(selected))
        .into()
}

/// The chip of one smart crate.
fn crate_chip<'a>(state: &'a AppState, crate_: &'a SmartCrate) -> Element<'a, Message> {
    let selected = state.selected_smart_crate == Some(crate_.id);

    button(text(crate_.name.as_str()).size(11))
        .on_press(Message::SelectSmartCrate(Some(crate_.id)))
        .style(theme::chip_button_style(selected))
        .into()
}

/// The button that deletes a crate of the user.
fn delete_button(id: i64) -> Element<'static, Message> {
    button(text("x").size(11).color(TOKENS.text_muted))
        .on_press(Message::DeleteSmartCrate(id))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(DELETE_WIDTH))
        .into()
}

/// The button that saves the filters of the panel as a new crate.
fn save_button() -> Element<'static, Message> {
    button(text("+ Save Crate").size(11))
        .on_press(Message::SaveSmartCrate)
        .style(theme::secondary_button_style())
        .into()
}

/// The quick tempo filter.
///
/// The two fields are the lower and the upper bound of the tempo.  A
/// field that is empty means "no bound"; a field that is not a number
/// is ignored, so a typo never empties the list without an answer.
pub fn tempo_inputs(state: &AppState) -> Element<'_, Message> {
    let lower = field::text_field(
        TextField::BpmMin,
        text_input("min", state.bpm_min_input.as_str())
            .on_input(Message::BpmMinChanged)
            .style(theme::text_input_style())
            .width(Length::Fixed(64.0)),
    );

    let upper = field::text_field(
        TextField::BpmMax,
        text_input("max", state.bpm_max_input.as_str())
            .on_input(Message::BpmMaxChanged)
            .style(theme::text_input_style())
            .width(Length::Fixed(64.0)),
    );

    row![
        text("BPM").size(11).color(TOKENS.text_muted),
        lower,
        text("to").size(11).color(TOKENS.text_muted),
        upper,
        text("The crates use these bounds as well.")
            .size(10)
            .color(TOKENS.text_muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// The hint that names the rules of the chosen crate.
///
/// The hint is quiet when no crate is chosen: the chip of "All Tracks"
/// says enough then.
pub fn crate_hint(state: &AppState) -> Option<Element<'_, Message>> {
    let crate_ = state.selected_crate()?;

    Some(
        text(format!("{} — {}", crate_.name, crate_.filter.describe()))
            .size(10)
            .color(TOKENS.text_muted)
            .into(),
    )
}
