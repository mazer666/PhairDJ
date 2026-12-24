// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/hot_cues.rs — the four hot cue pads of a deck.
//!
//! Every pad has its own colour: the colour of the pad is the colour
//! of the marker the pad draws on the waveform, so a DJ can tell the
//! four cue points apart while the music plays.
//!
//! A pad that holds a cue point is filled with its colour; an empty pad
//! keeps the outline.  The small button next to a pad removes the cue
//! point of that pad.

use iced::widget::{button, row, text};
use iced::{Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, HOT_CUE_SLOTS};
use crate::theme::{self, TOKENS};

/// The row with the four hot cue pads of a deck.
pub(super) fn hot_cue_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let mut pads: Vec<Element<'_, Message>> = Vec::with_capacity(HOT_CUE_SLOTS);

    for slot in 0..HOT_CUE_SLOTS {
        pads.push(hot_cue_pad(state, index, slot));
    }

    row![
        text("HOT CUE").size(10).color(TOKENS.text_muted),
        row(pads).spacing(6),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// One hot cue pad with the button that clears it.
fn hot_cue_pad(state: &AppState, index: u32, slot: usize) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let color = theme::hot_cue_color(slot);
    let armed = deck.has_hot_cue(slot);

    let pad = button(text(format!("{}", slot + 1)).size(12).color(if armed {
        TOKENS.background
    } else {
        color
    }))
    .on_press(Message::Dj(DjMessage::HotCuePad {
        deck: index,
        slot: slot as u32,
    }))
    .style(theme::hot_cue_pad_style(color, armed))
    .width(Length::Fixed(38.0));

    let clear = button(
        text("x")
            .size(10)
            .color(if armed { color } else { TOKENS.text_subtle }),
    )
    .on_press(Message::Dj(DjMessage::ClearHotCue {
        deck: index,
        slot: slot as u32,
    }))
    .style(theme::hot_cue_clear_style(color))
    .width(Length::Fixed(20.0));

    row![pad, clear].spacing(2).into()
}
