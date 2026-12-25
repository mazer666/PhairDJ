// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/filter.rs — the filter of a deck and its resonance.
//!
//! The filter of a deck has two controls: the sweep of the filter and
//! the resonance (Q) of its sections (MIXER-002).
//!
//! The sweep is the bipolar row: the readout names what the filter
//! really does — a flat filter, a low-pass or a high-pass with its
//! corner frequency.  The corner frequency is the one the engine
//! reports, so the readout cannot promise a frequency the engine does
//! not use.  The button next to the knob puts the filter back into the
//! bypass position with one click, without the DJ having to hunt for
//! the row of the resets.
//!
//! The resonance stands right below the sweep: it says how much the
//! filter rings around its corner frequency, and the readout names the
//! value the DJ knows ("Q 0.71" is a filter that does not ring at all).
//! The button next to it puts the resonance back to its default without
//! touching the sweep.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, row, slider, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{
    filter_is_flat, filter_readout, filter_resonance_label, DjMessage, DEFAULT_FILTER_RESONANCE,
    MAX_FILTER_RESONANCE, MIN_FILTER_RESONANCE,
};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The bipolar filter of a deck.
///
/// The readout names what the filter really does: a flat filter, a
/// low-pass or a high-pass with its corner frequency.  The button next
/// to the knob puts the filter back into the bypass position with one
/// click, without the DJ having to hunt for the row of the resets.
pub(super) fn filter_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let filter_slider = slider(-1.0..=1.0, deck.filter, move |value| {
        Message::Dj(DjMessage::SetFilter { deck: index, value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fill);

    let readout = text(filter_readout(deck.filter, deck.filter_cutoff_hz))
        .size(10)
        .color(if filter_is_flat(deck.filter, deck.filter_cutoff_hz) {
            TOKENS.text_muted
        } else {
            TOKENS.text
        })
        .width(Length::Fixed(80.0));

    let reset = button(text("RST").size(9).color(TOKENS.text_muted))
        .on_press(Message::Dj(DjMessage::ResetFilter(index as usize)))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(40.0));

    row![
        text("FILTER").size(10).color(TOKENS.text_muted),
        filter_slider,
        readout,
        reset,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The resonance of the filter of a deck.
///
/// The row stands right below the sweep of the filter: the two controls
/// belong together, and the DJ reaches for both when a filter rings
/// too much.  The readout names the value in the unit of the booth.
pub(super) fn resonance_row(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let resonance_slider = slider(
        MIN_FILTER_RESONANCE..=MAX_FILTER_RESONANCE,
        deck.filter_resonance,
        move |value| {
            Message::Dj(DjMessage::SetFilterResonance {
                deck: index,
                resonance: value,
            })
        },
    )
    .step(0.01_f32)
    .style(theme::slider_style(accent))
    .width(Length::Fill);

    let readout = text(filter_resonance_label(deck.filter_resonance))
        .size(10)
        .color(TOKENS.text)
        .width(Length::Fixed(58.0));

    // The button is quiet when the resonance already stands at the
    // default: there is nothing to put back.
    let at_default = (deck.filter_resonance - DEFAULT_FILTER_RESONANCE).abs() < 0.005;
    let reset = button(text("RST").size(9).color(if at_default {
        TOKENS.text_subtle
    } else {
        TOKENS.text_muted
    }))
    .on_press(Message::Dj(DjMessage::ResetFilterResonance(index as usize)))
    .style(theme::secondary_button_style())
    .width(Length::Fixed(40.0));

    row![
        text("RES").size(10).color(TOKENS.text_muted),
        resonance_slider,
        readout,
        reset,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
