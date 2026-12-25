// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/channel.rs — the channel strip of a deck.
//!
//! The strip stands at the inner edge of a deck, next to the mixer: the
//! equaliser, the filter, the fader of the channel and the meter of the
//! channel.  The faders stand upright, so that the strip reads like the
//! strip of a mixer and the two decks mirror each other.

use iced::widget::{button, column, row, text, vertical_slider};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{filter_is_flat, filter_readout, filter_resonance_label, DjMessage, STEM_NAMES};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The width of the channel strip.
pub(crate) const CHANNEL_STRIP_WIDTH: f32 = 146.0;

/// The height of a fader of the strip.
const FADER_HEIGHT: f32 = 118.0;

/// The width of one fader of the strip.
const FADER_WIDTH: f32 = 20.0;

/// The largest linear gain of a band of the equaliser.
///
/// The engine cuts the gain to `EQ_MAX_LINEAR_GAIN` (10 dB); the slider
/// of the studio covers the same range, so the handle never stands
/// outside of what the engine accepts.
const EQ_MAX_LINEAR_GAIN: f32 = 3.162_277_7;

/// The channel strip of a deck.
pub(super) fn channel_strip(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    // A deck that really plays separated stems shows the faders of the
    // stems instead of the faders of the equaliser: the strip then
    // speaks for the signal the DJ hears.
    if super::mixer::stems_are_live(deck) {
        return stems_strip(state, index);
    }

    let equaliser = row![
        eq_fader(state, index, 0, "LOW"),
        eq_fader(state, index, 1, "MID"),
        eq_fader(state, index, 2, "HIGH"),
    ]
    .spacing(3);

    let filter = column![
        vertical_slider::VerticalSlider::new(-1.0..=1.0, deck.filter, move |value| {
            Message::Dj(DjMessage::SetFilter { deck: index, value })
        })
        .step(0.01_f32)
        .style(theme::slider_style(accent))
        .width(FADER_WIDTH)
        .height(Length::Fixed(FADER_HEIGHT)),
        text(filter_readout(deck.filter, deck.filter_cutoff_hz))
            .size(7)
            .color(if filter_is_flat(deck.filter, deck.filter_cutoff_hz) {
                TOKENS.text_muted
            } else {
                TOKENS.info
            }),
    ]
    .spacing(2)
    .align_x(Alignment::Center);

    // The button that puts the resonance of the filter back to its
    // default: a filter with a wide resonance is hard to get out of.
    let reset_resonance = button(text("RESET").size(8))
        .on_press(Message::Dj(DjMessage::ResetFilterResonance(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    let resonance = column![
        vertical_slider::VerticalSlider::new(
            crate::dj::MIN_FILTER_RESONANCE..=crate::dj::MAX_FILTER_RESONANCE,
            deck.filter_resonance,
            move |resonance| Message::Dj(DjMessage::SetFilterResonance {
                deck: index,
                resonance
            }),
        )
        .step(0.1_f32)
        .style(theme::slider_style(accent))
        .width(FADER_WIDTH)
        .height(Length::Fixed(FADER_HEIGHT)),
        text(filter_resonance_label(deck.filter_resonance))
            .size(7)
            .color(TOKENS.text_muted),
        reset_resonance,
    ]
    .spacing(2)
    .align_x(Alignment::Center);

    // The headphone cue of the channel: the DJ hears the deck in the
    // headphones while the room keeps the program.
    let cue = button(text("PFL").size(9).color(if deck.cue_enabled {
        TOKENS.background
    } else {
        TOKENS.text_muted
    }))
    .on_press(Message::Dj(DjMessage::ToggleDeckCue(index as usize)))
    .style(theme::toggle_button_style(deck.cue_enabled, accent))
    .width(Length::Fill);

    let fader = column![
        vertical_slider::VerticalSlider::new(0.0..=1.0, deck.fader, move |value| {
            Message::Dj(DjMessage::SetFader { deck: index, value })
        })
        .step(0.01_f32)
        .style(theme::slider_style(accent))
        .width(24.0)
        .height(Length::Fixed(FADER_HEIGHT)),
        text("VOL").size(8).color(TOKENS.text_muted),
        cue,
    ]
    .spacing(2)
    .align_x(Alignment::Center);

    row![
        equaliser,
        filter,
        resonance,
        fader,
        super::level_meters::channel_meters(state, index),
    ]
    .spacing(4)
    .align_y(Alignment::End)
    .width(Length::Fixed(CHANNEL_STRIP_WIDTH))
    .into()
}

/// One fader of the equaliser with the button that kills the band.
fn eq_fader<'a>(
    state: &'a AppState,
    index: u32,
    band: u32,
    label: &'static str,
) -> Element<'a, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);
    let gain = deck.eq_gain(band);

    let fader = vertical_slider::VerticalSlider::new(0.0..=EQ_MAX_LINEAR_GAIN, gain, move |gain| {
        Message::Dj(DjMessage::SetEq {
            deck: index,
            band,
            gain,
        })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(FADER_WIDTH)
    .height(Length::Fixed(FADER_HEIGHT));

    let kill = button(text("K").size(8))
        .on_press(Message::Dj(DjMessage::ToggleEqKill { deck: index, band }))
        .style(theme::secondary_button_style())
        .width(Length::Fill);

    column![
        fader,
        text(label).size(8).color(TOKENS.text_muted),
        kill,
        text(crate::dj::eq_gain_label(gain))
            .size(7)
            .color(TOKENS.text_subtle),
    ]
    .spacing(1)
    .align_x(Alignment::Center)
    .width(Length::Fixed(FADER_WIDTH + 4.0))
    .into()
}

/// The faders of the separated stems of a deck.
fn stems_strip(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let mut faders: Vec<Element<'_, Message>> = Vec::with_capacity(STEM_NAMES.len());

    for (stem, name) in STEM_NAMES.iter().enumerate() {
        let stem_index = stem as u32;
        let fader = vertical_slider::VerticalSlider::new(
            0.0..=1.5,
            deck.effective_stem_gain(stem),
            move |gain| {
                Message::Dj(DjMessage::SetStemGain {
                    deck: index,
                    stem: stem_index,
                    gain,
                })
            },
        )
        .step(0.01_f32)
        .style(theme::slider_style(accent))
        .width(FADER_WIDTH)
        .height(Length::Fixed(FADER_HEIGHT));

        let mute = button(text("M").size(8))
            .on_press(Message::Dj(DjMessage::ToggleStemMute {
                deck: index,
                stem: stem_index,
            }))
            .style(theme::toggle_button_style(deck.is_stem_muted(stem), accent))
            .width(Length::Fill);

        faders.push(
            column![fader, text(*name).size(7).color(TOKENS.text_muted), mute,]
                .spacing(1)
                .align_x(Alignment::Center)
                .width(Length::Fixed(FADER_WIDTH + 4.0))
                .into(),
        );
    }

    row![row(faders).spacing(3)]
        .spacing(4)
        .align_y(Alignment::End)
        .width(Length::Fixed(CHANNEL_STRIP_WIDTH))
        .into()
}
