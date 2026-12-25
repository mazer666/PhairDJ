// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/beat_roll.rs — the beat-roll pads of a deck.
//!
//! The four pads play a quarter of a beat, a half beat, a beat and two
//! beats of the track in a loop.  While the pads run the deck keeps the
//! track playing underneath: the deck resumes where the track was when
//! the pad is pressed again.
//!
//! The pad that runs is latched; pressing it again ends the beat-roll.

use iced::widget::{button, horizontal_space, row, text};
use iced::{Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, BEAT_ROLL_BEATS};
use crate::panels::labels::{label_padding, one_line};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The width of one pad of the beat-roll.
///
/// The pads carry a fraction ("1/4B"), so the button needs the room for
/// the whole fraction: a label that breaks in two lines would make the
/// row of the pads taller than the rest of the deck.
const PAD_WIDTH: f32 = 44.0;

/// The row with the pads of the beat-roll of a deck.
pub(super) fn beat_roll_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let mut buttons: Vec<Element<'_, Message>> = Vec::with_capacity(BEAT_ROLL_BEATS.len());

    for beats in BEAT_ROLL_BEATS {
        let active = deck.beat_roll_is_active_at(beats);

        let button = button(one_line(beat_roll_label(beats)).size(10).color(if active {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::Dj(DjMessage::ToggleBeatRoll {
            deck: index,
            beats,
        }))
        .style(theme::toggle_button_style(active, accent))
        .padding(label_padding())
        .width(Length::Fixed(PAD_WIDTH));

        buttons.push(button.into());
    }

    // The length of the running beat-roll: the DJ sees how much of the
    // track is left before the deck comes back.
    let length = match deck.beat_roll_beats {
        Some(beats) => format!("{:.2} s", state.dj.beat_roll_seconds(index, beats)),
        None => "—".to_string(),
    };

    // A deck without a known tempo runs the beat-roll in the fallback
    // tempo; the row says so, so the DJ is not surprised by the length.
    let label = if deck.bpm > 0.0 {
        "BEAT ROLL".to_string()
    } else {
        format!("BEAT ROLL · {:.0} BPM", state.dj.fallback_bpm())
    };

    row![
        text(label).size(10).color(TOKENS.text_muted),
        row(buttons).spacing(4),
        horizontal_space(),
        text(length).size(10).color(TOKENS.text_muted),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The name of a pad of the beat-roll.
///
/// The pads count in beats: a quarter, a half, one and two.
fn beat_roll_label(beats: f32) -> &'static str {
    match beats {
        0.25 => "1/4B",
        0.5 => "1/2B",
        1.0 => "1B",
        _ => "2B",
    }
}
