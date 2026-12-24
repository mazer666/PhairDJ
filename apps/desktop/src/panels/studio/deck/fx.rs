// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/fx.rs — the effect rack of a deck.
//!
//! The chip with the name "FX" opens the rack of a deck.  The rack
//! carries the stereo echo and the stereo reverb:
//!
//!   - the echo has a wet mix, a feedback and the beat division it is
//!     locked to; the delay of the echo follows the tempo of the deck,
//!     so it stays in time with the track,
//!   - the reverb has a wet mix and a decay.
//!
//! The rack carries a mix as well: it scales the wet share of both
//! effects, so the DJ can take the whole rack out of the mix and put it
//! back without losing the setting of the effects.
//!
//! The button "OFF" clears both effects of the deck.  The feedback, the
//! decay and the division stay as they are, so the DJ gets the same
//! sound back when the effect is switched on again.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, horizontal_space, row, slider, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, ECHO_DIVISIONS};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The width of a fader of the rack.
const FADER_WIDTH: f32 = 74.0;

/// The width of a button of a beat division.
const DIVISION_WIDTH: f32 = 34.0;

/// The rack of the effects of a deck.
///
/// The chip is always visible; the rack itself is only shown when the
/// chip is switched on.
pub(super) fn fx_rack(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let chip = button(
        text("FX")
            .size(10)
            .color(if deck.fx_expanded || deck.fx_is_active() {
                TOKENS.background
            } else {
                TOKENS.text_muted
            }),
    )
    .on_press(Message::Dj(DjMessage::ToggleFxPanel { deck: index }))
    .style(theme::toggle_button_style(
        deck.fx_expanded || deck.fx_is_active(),
        accent,
    ))
    .width(Length::Fixed(40.0));

    if !deck.fx_expanded {
        return row![
            chip,
            horizontal_space(),
            text("echo + reverb").size(9).color(TOKENS.text_subtle),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into();
    }

    column![
        row![chip, horizontal_space(), delay_label(state, index)].spacing(8),
        mix_row(state, index),
        echo_row(state, index),
        division_row(state, index),
        reverb_row(state, index),
    ]
    .spacing(6)
    .width(Length::Fill)
    .into()
}

/// The wet/dry mix of the rack of a deck.
///
/// The mix scales the wet share of both effects: at zero the deck is
/// dry, at one the effects are as wet as their own wet mix says.
fn mix_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let mix = slider(0.0..=1.0, deck.fx_mix, move |value| {
        Message::Dj(DjMessage::SetFxMix { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    row![
        text("MIX").size(9).color(TOKENS.text_muted),
        mix,
        text(format!("{:.0} %", deck.fx_mix * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The label that shows the delay of the echo.
///
/// The value is the delay the engine really plays with: it follows the
/// tempo of the deck and the beat division of the echo.
fn delay_label(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);

    text(format!("ECHO {:.0} ms", deck.echo_delay_ms))
        .size(9)
        .color(TOKENS.text_muted)
        .into()
}

/// The wet mix and the feedback of the echo.
fn echo_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let wet = slider(0.0..=1.0, deck.echo_wet, move |value| {
        Message::Dj(DjMessage::SetFxEchoWet { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    let feedback = slider(0.0..=0.9, deck.echo_feedback, move |value| {
        Message::Dj(DjMessage::SetFxEchoFeedback { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    row![
        text("WET").size(9).color(TOKENS.text_muted),
        wet,
        text(format!("{:.0} %", deck.echo_wet * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
        text("FB").size(9).color(TOKENS.text_muted),
        feedback,
        text(format!("{:.0} %", deck.echo_feedback * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The beat divisions the echo can be locked to.
///
/// The button of the division the echo runs in is latched.
fn division_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let mut buttons: Vec<Element<'_, Message>> = Vec::with_capacity(ECHO_DIVISIONS.len());

    for division in ECHO_DIVISIONS {
        let active = deck.echo_division == division;

        let button = button(text(division.label()).size(10).color(if active {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::Dj(DjMessage::SetFxEchoDivision {
            deck: index,
            division,
        }))
        .style(theme::toggle_button_style(active, accent))
        .width(Length::Fixed(DIVISION_WIDTH));

        buttons.push(button.into());
    }

    row![
        text("BEAT").size(9).color(TOKENS.text_muted),
        row(buttons).spacing(4),
        horizontal_space(),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The wet mix and the decay of the reverb, and the button that clears
/// both effects of the deck.
fn reverb_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let wet = slider(0.0..=1.0, deck.reverb_wet, move |value| {
        Message::Dj(DjMessage::SetFxReverbWet { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    let decay = slider(0.0..=0.95, deck.reverb_decay, move |value| {
        Message::Dj(DjMessage::SetFxReverbDecay { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    let off = button(text("OFF").size(10).color(TOKENS.danger))
        .on_press(Message::Dj(DjMessage::ClearDeckFx { deck: index }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(44.0));

    row![
        text("REV").size(9).color(TOKENS.text_muted),
        wet,
        text(format!("{:.0} %", deck.reverb_wet * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
        text("DEC").size(9).color(TOKENS.text_muted),
        decay,
        text(format!("{:.0} %", deck.reverb_decay * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
        off,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
