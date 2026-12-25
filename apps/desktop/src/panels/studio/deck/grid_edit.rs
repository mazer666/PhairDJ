// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/grid_edit.rs — the manual editing of the beatgrid.
//!
//! The three buttons are the fine correction of a grid that is a little
//! off: the downbeat is put under the playhead, and the two arrows move
//! the first beat of the grid ten milliseconds to the left or to the
//! right (BPM-003).
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::Message;
use crate::dj::{DjMessage, BEATGRID_SHIFT_MS};
use crate::panels::labels::{label_padding, one_line};
use crate::theme::{self, TOKENS};

/// The width of the button that moves the grid.
const SHIFT_BUTTON_WIDTH: f32 = 28.0;

/// The width of the button that puts the downbeat under the playhead.
///
/// The button carries a word of eight letters: the room of the label
/// keeps the word on one line, so the row of the grid keeps its height.
const DOWNBEAT_BUTTON_WIDTH: f32 = 82.0;

/// The row with the manual editing of the beatgrid of a deck.
pub(super) fn grid_edit_row(index: u32) -> Element<'static, Message> {
    // The shift of the grid: the first beat of the grid moves a little
    // to the left or to the right.
    let shift_back = button(one_line("<").size(10))
        .on_press(Message::Dj(DjMessage::ShiftBeatgrid {
            deck: index as usize,
            delta_ms: -BEATGRID_SHIFT_MS,
        }))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fixed(SHIFT_BUTTON_WIDTH));

    // The downbeat: the first beat of the grid moves under the
    // playhead, so the bars of the track stand where the DJ hears them.
    let downbeat = button(one_line("DOWNBEAT").size(10))
        .on_press(Message::Dj(DjMessage::SetDownbeat(index as usize)))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fixed(DOWNBEAT_BUTTON_WIDTH));

    let shift_forward = button(one_line(">").size(10))
        .on_press(Message::Dj(DjMessage::ShiftBeatgrid {
            deck: index as usize,
            delta_ms: BEATGRID_SHIFT_MS,
        }))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fixed(SHIFT_BUTTON_WIDTH));

    row![
        text("GRID").size(10).color(TOKENS.text_muted),
        shift_back,
        downbeat,
        shift_forward,
        horizontal_space(),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
