// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/sampler_pads.rs — the buttons that load a file into a pad.
//!
//! The library and the quick library of the studio show the same four
//! buttons for every track: they load the file of the track into pad 1
//! … pad 4 of the performance sampler (SAMPLER-001).
//!
//! The buttons live in their own module, so that both libraries offer
//! the same gesture in the same way.

use std::path::PathBuf;

use iced::widget::button;
use iced::{Element, Length};

use crate::app::Message;
use crate::dj::{DjMessage, SAMPLER_SLOT_COUNT};
use crate::theme::{self, TOKENS};

/// The width of one button of a pad.
const PAD_BUTTON_WIDTH: f32 = 26.0;

/// The buttons that load a file into the pads of the sampler.
///
/// The buttons are named after the pad they load into, so that the DJ
/// sees which pad a file goes to.
pub fn pad_buttons(path: &str) -> Element<'static, Message> {
    let mut buttons: Vec<Element<'static, Message>> = Vec::with_capacity(SAMPLER_SLOT_COUNT);

    for slot in 0..SAMPLER_SLOT_COUNT {
        buttons.push(
            button(text_label(slot))
                .on_press(Message::Dj(DjMessage::LoadSample {
                    slot: slot as u8,
                    path: PathBuf::from(path),
                }))
                .style(theme::deck_load_button_style(TOKENS.accent))
                .width(Length::Fixed(PAD_BUTTON_WIDTH))
                .into(),
        );
    }

    iced::widget::row(buttons).spacing(2).into()
}

/// The label of the button of a pad.
fn text_label(slot: usize) -> iced::widget::Text<'static> {
    iced::widget::text(format!("P{}", slot + 1))
        .size(9)
        .color(TOKENS.accent)
}
