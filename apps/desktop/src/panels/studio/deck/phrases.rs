// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/phrases.rs — the phrase strip of a deck.
//!
//! The strip shows the sections of the track that were detected from
//! the beatgrid and the waveform (BPM-004).  Every section is a pill
//! that jumps the deck to the downbeat of its phrase; the two buttons
//! next to it move the deck by a whole phrase in each direction.
//!
//! A deck whose track has no beatgrid or no waveform has no pills: the
//! strip says so instead of showing something it cannot measure.

use iced::widget::{button, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, PHRASE_BARS};
use crate::theme::{self, TOKENS};

/// The width of a pill of the strip.
const PILL_WIDTH: f32 = 52.0;

/// The width of the button that steps over a phrase.
const JUMP_WIDTH: f32 = 46.0;

/// The phrase strip of a deck.
pub(super) fn phrase_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let phrases = state.dj.phrases(index);

    let mut pills: Vec<Element<'_, Message>> = Vec::with_capacity(phrases.len());

    for (number, marker) in phrases.iter().enumerate() {
        let color = theme::section_color(marker.kind);

        let pill = button(text(marker.label.clone()).size(9).color(color))
            .on_press(Message::Dj(DjMessage::JumpToPhrase {
                deck: index,
                phrase: number as u32,
            }))
            .style(theme::secondary_button_style())
            .width(Length::Fixed(PILL_WIDTH));

        pills.push(pill.into());
    }

    // A deck without measurable sections says so; the strip never
    // pretends to know the form of a track it could not measure.
    let body: Element<'_, Message> = if pills.is_empty() {
        text("No phrases yet")
            .size(9)
            .color(TOKENS.text_subtle)
            .into()
    } else {
        row(pills).spacing(4).into()
    };

    let back = button(text(format!("-{PHRASE_BARS}B")).size(9))
        .on_press(Message::Dj(DjMessage::PhraseJump {
            deck: index,
            bars: -(PHRASE_BARS as i32),
        }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(JUMP_WIDTH));

    let forward = button(text(format!("+{PHRASE_BARS}B")).size(9))
        .on_press(Message::Dj(DjMessage::PhraseJump {
            deck: index,
            bars: PHRASE_BARS as i32,
        }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(JUMP_WIDTH));

    row![
        text("PHRASE").size(9).color(TOKENS.text_muted),
        body,
        iced::widget::horizontal_space(),
        back,
        forward,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
