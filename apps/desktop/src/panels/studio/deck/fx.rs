// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/fx.rs — the effect rack of a deck.
//!
//! The chip with the name "FX" opens the rack of a deck.  The rack
//! carries four effects: the stereo echo, the stereo reverb, the stereo
//! flanger and the stereo phaser.
//!
//! The rack is compact, like the rack of djay Pro:
//!
//!   - a row of four pills names the effects; the pill of the effect
//!     that is in front is latched, and the controls below belong to it,
//!   - the controls of the effect in front are a wet mix and its own
//!     parameters: the feedback and the beat division of the echo, the
//!     decay of the reverb, the rate, the depth and the feedback of the
//!     flanger and of the phaser,
//!   - the mix of the rack scales the wet share of every effect, so the
//!     DJ can take the whole rack out of the mix and put it back without
//!     losing the settings of the effects,
//!   - the button "RST" clears the effects of the deck.  The feedback,
//!     the decay, the division and the modulation stay as they are, so
//!     the DJ gets the same sound back when the effect is switched on
//!     again.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, horizontal_space, row, slider, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{DjMessage, FxParameter, FxSlot, ECHO_DIVISIONS};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The width of a fader of the rack.
const FADER_WIDTH: f32 = 74.0;

/// The width of a pill of the slots.
const SLOT_WIDTH: f32 = 40.0;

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
            text("4 effects").size(9).color(TOKENS.text_subtle),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into();
    }

    column![
        row![chip, horizontal_space(), status_label(state, index)].spacing(8),
        slot_row(state, index),
        wet_row(state, index),
        parameter_row(state, index),
        mix_row(state, index),
    ]
    .spacing(6)
    .width(Length::Fill)
    .into()
}

/// The label that names the effect in front and its delay.
///
/// The delay is the one the engine really plays with: it follows the
/// tempo of the deck and the beat division of the echo.
fn status_label(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);

    let label = match deck.selected_fx_slot {
        FxSlot::Echo => format!("ECHO {:.0} ms", deck.echo_delay_ms),
        FxSlot::Reverb => "REVERB".to_string(),
        FxSlot::Flanger => format!("FLANGER {:.2} Hz", deck.flanger_rate_hz),
        FxSlot::Phaser => format!("PHASER {:.2} Hz", deck.phaser_rate_hz),
    };

    text(label).size(9).color(TOKENS.text_muted).into()
}

/// The row of the pills that name the effects of the rack.
///
/// The pill of the effect in front is latched; the other effects keep
/// their settings.
fn slot_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let mut pills: Vec<Element<'_, Message>> = Vec::with_capacity(FxSlot::all().len());

    for slot in FxSlot::all() {
        let active = deck.selected_fx_slot == slot;

        let pill = button(text(slot.label()).size(10).color(if active {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::Dj(DjMessage::SelectFxSlot { deck: index, slot }))
        .style(theme::toggle_button_style(active, accent))
        .width(Length::Fixed(SLOT_WIDTH));

        pills.push(pill.into());
    }

    row![row(pills).spacing(4), horizontal_space()]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// The wet mix of the effect in front.
fn wet_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);
    let slot = deck.selected_fx_slot;

    let wet = match slot {
        FxSlot::Echo => deck.echo_wet,
        FxSlot::Reverb => deck.reverb_wet,
        FxSlot::Flanger => deck.flanger_wet,
        FxSlot::Phaser => deck.phaser_wet,
    };

    let slider = slider(0.0..=1.0, wet, move |value| {
        Message::Dj(match slot {
            FxSlot::Echo => DjMessage::SetFxEchoWet { deck: index, value },
            FxSlot::Reverb => DjMessage::SetFxReverbWet { deck: index, value },
            FxSlot::Flanger => DjMessage::SetFxParameter {
                deck: index,
                parameter: FxParameter::FlangerWet,
                value,
            },
            FxSlot::Phaser => DjMessage::SetFxParameter {
                deck: index,
                parameter: FxParameter::PhaserWet,
                value,
            },
        })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    row![
        text("WET").size(9).color(TOKENS.text_muted),
        slider,
        text(format!("{:.0} %", wet * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The parameters of the effect in front.
///
/// Every effect has its own parameters: the echo has its feedback, the
/// reverb its decay, the flanger and the phaser their rate, their depth
/// and their feedback.
fn parameter_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);

    match deck.selected_fx_slot {
        FxSlot::Echo => echo_parameters(state, index),
        FxSlot::Reverb => reverb_parameters(state, index),
        FxSlot::Flanger => modulation_parameters(state, index, FxSlot::Flanger),
        FxSlot::Phaser => modulation_parameters(state, index, FxSlot::Phaser),
    }
}

/// The feedback of the echo.
fn echo_parameters(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let feedback_slider = slider(0.0..=0.9, deck.echo_feedback, move |value| {
        Message::Dj(DjMessage::SetFxEchoFeedback { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    row![
        text("FB").size(9).color(TOKENS.text_muted),
        feedback_slider,
        text(format!("{:.0} %", deck.echo_feedback * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
        beat_row(state, index),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The beat divisions the echo can be locked to.
///
/// The button of the division the echo runs in is latched.
fn beat_row(state: &AppState, index: u32) -> Element<'_, Message> {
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
        row(buttons).spacing(4)
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// The decay of the reverb.
fn reverb_parameters(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let decay = slider(0.0..=0.95, deck.reverb_decay, move |value| {
        Message::Dj(DjMessage::SetFxReverbDecay { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    row![
        text("DEC").size(9).color(TOKENS.text_muted),
        decay,
        text(format!("{:.0} %", deck.reverb_decay * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The rate, the depth and the feedback of the flanger or of the phaser.
///
/// The two effects share their shape, so they share their controls.
fn modulation_parameters(state: &AppState, index: u32, slot: FxSlot) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let (rate_hz, depth, feedback) = match slot {
        FxSlot::Flanger => (
            deck.flanger_rate_hz,
            deck.flanger_depth,
            deck.flanger_feedback,
        ),
        _ => (deck.phaser_rate_hz, deck.phaser_depth, deck.phaser_feedback),
    };

    let (rate_parameter, depth_parameter, feedback_parameter) = match slot {
        FxSlot::Flanger => (
            FxParameter::FlangerRate,
            FxParameter::FlangerDepth,
            FxParameter::FlangerFeedback,
        ),
        _ => (
            FxParameter::PhaserRate,
            FxParameter::PhaserDepth,
            FxParameter::PhaserFeedback,
        ),
    };

    let rate_slider = slider(0.05..=8.0, rate_hz, move |value| {
        Message::Dj(DjMessage::SetFxParameter {
            deck: index,
            parameter: rate_parameter,
            value,
        })
    })
    .step(0.05_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    let depth_slider = slider(0.0..=1.0, depth, move |value| {
        Message::Dj(DjMessage::SetFxParameter {
            deck: index,
            parameter: depth_parameter,
            value,
        })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    let feedback_slider = slider(0.0..=0.9, feedback, move |value| {
        Message::Dj(DjMessage::SetFxParameter {
            deck: index,
            parameter: feedback_parameter,
            value,
        })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fixed(FADER_WIDTH));

    row![
        text("RATE").size(9).color(TOKENS.text_muted),
        rate_slider,
        text(format!("{rate_hz:.2} Hz"))
            .size(9)
            .color(TOKENS.text_muted),
        text("DEP").size(9).color(TOKENS.text_muted),
        depth_slider,
        text(format!("{:.0} %", depth * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
        text("FB").size(9).color(TOKENS.text_muted),
        feedback_slider,
        text(format!("{:.0} %", feedback * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The wet/dry mix of the rack of a deck and the button that clears it.
///
/// The mix scales the wet share of every effect: at zero the deck is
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

    let reset = button(text("RST").size(10).color(TOKENS.danger))
        .on_press(Message::Dj(DjMessage::ClearDeckFx { deck: index }))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(40.0));

    row![
        text("MIX").size(9).color(TOKENS.text_muted),
        mix,
        text(format!("{:.0} %", deck.fx_mix * 100.0))
            .size(9)
            .color(TOKENS.text_muted),
        horizontal_space(),
        reset,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
