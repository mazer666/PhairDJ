// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/sampler.rs — the strip of the performance sampler.
//!
//! The strip holds the four pads of the sampler (SAMPLER-001).  A pad
//! plays a short sample: the big button of the pad triggers it, the
//! small buttons switch the loop and the choke on and off, the fader
//! sets the gain of the pad and the stop button ends the sample.
//!
//! A pad that sounds wears the accent of the sampler, so the DJ sees
//! which pad is playing without reading a word.  A pad that loops
//! stops when it is pressed a second time: the second press is the
//! same gesture as the first one, only the pad is already running.
//!
//! The panel holds no state of its own: it shows the state of the
//! sampler of the studio and sends the messages of the studio.  Every
//! colour and every style comes from the token set of the `theme`
//! module.

use iced::widget::{button, column, container, row, slider, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, SamplerPadState, MAX_SAMPLE_GAIN, MIN_SAMPLE_GAIN, SAMPLER_SLOT_COUNT};
use crate::panels::labels::{label_padding, one_line};
use crate::theme::{self, TOKENS};

/// The width of one pad of the sampler.
const PAD_WIDTH: f32 = 190.0;

/// The height of the button that triggers a pad.
const PAD_HEIGHT: f32 = 34.0;

/// The width of the small buttons of a pad.
const SMALL_BUTTON_WIDTH: f32 = 52.0;

/// The number of characters of the name of a sample that the pad shows.
const NAME_LENGTH: usize = 20;

/// The strip of the performance sampler.
pub fn sampler_strip(state: &AppState) -> Element<'_, Message> {
    let mut pads: Vec<Element<'_, Message>> = Vec::with_capacity(SAMPLER_SLOT_COUNT);
    let sampler = state.dj.sampler();

    for (index, pad) in sampler.pads.iter().enumerate() {
        pads.push(pad_view(index, pad));
    }

    let body = row![title_chip(), row(pads).spacing(8)]
        .spacing(10)
        .align_y(Alignment::Start);

    container(body)
        .padding(8)
        .style(theme::card_style())
        .width(Length::Fill)
        .into()
}

/// The chip that names the strip.
fn title_chip() -> Element<'static, Message> {
    container(text("SAMPLER").size(11).color(TOKENS.accent))
        .padding(4)
        .style(theme::deck_chip_style(TOKENS.accent))
        .into()
}

/// One pad of the sampler.
fn pad_view(index: usize, pad: &SamplerPadState) -> Element<'static, Message> {
    let slot = index as u8;

    let trigger = button(one_line(pad_label(pad)).size(11).color(if pad.playing {
        TOKENS.background
    } else {
        TOKENS.text_bright
    }))
    .on_press(Message::Dj(trigger_message(slot, pad)))
    .style(theme::sampler_pad_style(TOKENS.accent, pad.playing))
    .padding(label_padding())
    .width(Length::Fill)
    .height(Length::Fixed(PAD_HEIGHT));

    let loop_button = button(
        one_line("LOOP")
            .size(10)
            .color(toggle_color(pad.loop_enabled)),
    )
    .on_press(Message::Dj(DjMessage::ToggleSampleLoop { slot }))
    .style(theme::toggle_button_style(pad.loop_enabled, TOKENS.accent))
    .padding(label_padding())
    .width(Length::Fixed(SMALL_BUTTON_WIDTH));

    let choke_button = button(
        one_line("CHOKE")
            .size(10)
            .color(toggle_color(pad.choke_enabled)),
    )
    .on_press(Message::Dj(DjMessage::ToggleSampleChoke { slot }))
    .style(theme::toggle_button_style(pad.choke_enabled, TOKENS.accent))
    .padding(label_padding())
    .width(Length::Fixed(SMALL_BUTTON_WIDTH));

    let stop_button = button(one_line("STOP").size(10).color(TOKENS.text_muted))
        .on_press(Message::Dj(DjMessage::StopSample { slot }))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fill);

    let gain = slider(MIN_SAMPLE_GAIN..=MAX_SAMPLE_GAIN, pad.gain, move |value| {
        Message::Dj(DjMessage::SetSampleGain { slot, gain: value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.accent))
    .width(Length::Fill);

    let controls = column![
        row![loop_button, choke_button, stop_button]
            .spacing(4)
            .align_y(Alignment::Center),
        row![
            text("GAIN").size(9).color(TOKENS.text_muted),
            gain,
            text(format!("{:.2}x", pad.gain))
                .size(9)
                .color(TOKENS.text_subtle),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    ]
    .spacing(4);

    container(
        column![
            text(format!("PAD {}", index + 1))
                .size(10)
                .color(TOKENS.text_muted),
            trigger,
            controls,
        ]
        .spacing(4),
    )
    .padding(6)
    .style(theme::toolbar_style())
    .width(Length::Fixed(PAD_WIDTH))
    .into()
}

/// The message the trigger button sends.
///
/// A pad that loops and already sounds is stopped by the same press:
/// the loop would run forever otherwise.
fn trigger_message(slot: u8, pad: &SamplerPadState) -> DjMessage {
    if pad.playing && pad.loop_enabled {
        DjMessage::StopSample { slot }
    } else {
        DjMessage::TriggerSample { slot }
    }
}

/// The name the button of a pad shows.
///
/// A pad without a sample says so; the name of a long file is cut off,
/// so that the strip keeps its shape.
fn pad_label(pad: &SamplerPadState) -> String {
    match pad.name.as_deref() {
        Some(name) if name.chars().count() > NAME_LENGTH => {
            let mut short: String = name.chars().take(NAME_LENGTH).collect();
            short.push('\u{2026}');
            short
        }
        Some(name) => name.to_string(),
        None => "Empty".to_string(),
    }
}

/// The colour of the text of a switched on or off button.
fn toggle_color(active: bool) -> iced::Color {
    if active {
        TOKENS.background
    } else {
        TOKENS.text_muted
    }
}
