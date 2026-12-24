// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/loops.rs — the auto loop of a deck and its sizes.
//!
//! The four buttons place a loop of one, two, four or eight beats at
//! the playhead.  The button of the size the loop runs in is latched;
//! pressing it again removes the loop.

use iced::widget::{button, horizontal_space, row, text};
use iced::{Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, LOOP_BEAT_SIZES};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The row with the sizes of the auto loop of a deck.
pub(super) fn loop_size_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let mut buttons: Vec<Element<'_, Message>> = Vec::with_capacity(LOOP_BEAT_SIZES.len());

    for beats in LOOP_BEAT_SIZES {
        let active = deck.loop_is_active_at(beats);

        let button = button(text(format!("{beats}")).size(11).color(if active {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::Dj(DjMessage::SetLoopBeats { deck: index, beats }))
        .style(theme::toggle_button_style(active, accent))
        .width(Length::Fixed(38.0));

        buttons.push(button.into());
    }

    row![
        text("AUTO LOOP").size(10).color(TOKENS.text_muted),
        row(buttons).spacing(4),
        loop_button(state, index),
        horizontal_space(),
        text(format!("{:.1} s", state.dj.loop_seconds(index)))
            .size(10)
            .color(TOKENS.text_muted),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The button that switches the loop of a deck on and off.
///
/// The button keeps the size the loop was given last; the four buttons
/// above it choose that size.
fn loop_button(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    button(
        text(if deck.loop_enabled { "LOOP ON" } else { "LOOP" })
            .size(10)
            .color(if deck.loop_enabled {
                TOKENS.background
            } else {
                TOKENS.text_muted
            }),
    )
    .on_press(Message::Dj(DjMessage::ToggleLoop { deck: index }))
    .style(theme::toggle_button_style(deck.loop_enabled, accent))
    .width(Length::Fixed(64.0))
    .into()
}
