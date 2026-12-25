// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/deck/header.rs — the head of a deck.
//!
//! Three readouts stand above the platter of a deck:
//!
//!   * the name of the deck and the pill that shows which deck has the
//!     focus.  The pill of the focused deck wears the colour of that
//!     deck, so the DJ sees at a glance where the next action belongs;
//!   * the four LEDs of the beat counter.  The LED of the downbeat
//!     wears the colour of the deck, the LEDs of the other beats wear
//!     the info colour of the token set.  A deck without a beatgrid
//!     shows four quiet dots and no bar number, because a bar number
//!     that is guessed is worse than no bar number;
//!   * the time of the track.  The readout shows the time that is left
//!     by default and the time that ran after a click; in the last
//!     thirty seconds of a track it wears the danger colour, so the DJ
//!     sees the end of the track before the room hears it.
//!
//! The header carries the transport button and the button that clones
//! the deck: the clone puts the track of this deck onto the other one,
//! with the same tempo and the same place in the track.
//!
//! Every colour comes from the token set of the `theme` module.

use iced::widget::{button, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::{deck_beat_position, time_label, DjMessage, BEATS_PER_BAR};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The edge of one LED of the beat counter.
const LED_SIZE: f32 = 9.0;

/// The width of the time readout.
const TIME_WIDTH: f32 = 64.0;

/// The width of the pill that shows the focus.
const FOCUS_WIDTH: f32 = 58.0;

/// The width of the button that clones the deck.
const CLONE_WIDTH: f32 = 62.0;

/// The head of a deck: the name of the deck, the focus and the
/// transport button.
pub(super) fn deck_header(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let transport = button(
        text(if deck.playing { "PAUSE" } else { "PLAY" })
            .size(12)
            .color(if deck.playing {
                TOKENS.background
            } else {
                accent
            }),
    )
    .on_press(Message::Dj(DjMessage::TogglePlay { deck: index }))
    .style(theme::toggle_button_style(deck.playing, accent))
    .width(Length::Fixed(84.0));

    row![
        container(text(deck.label()).size(12).color(accent))
            .padding(4)
            .style(theme::deck_chip_style(accent)),
        focus_pill(state, index),
        horizontal_space(),
        clone_button(state, index),
        transport,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// The button that puts the track of a deck onto the other deck.
///
/// The button is only alive for a deck that holds a track: a deck
/// without one has nothing to clone.  When the other deck plays, the
/// button asks for a second click before it replaces the track, so a
/// click in the wrong place never cuts the sound of the room.
fn clone_button(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let pending = state.dj.clone_awaits_confirmation(index as usize);

    let label = if pending { "CONFIRM" } else { "CLONE" };

    let button = button(text(label).size(11).color(if pending {
        TOKENS.background
    } else {
        TOKENS.text_muted
    }))
    .style(theme::toggle_button_style(pending, TOKENS.warning))
    .width(Length::Fixed(CLONE_WIDTH));

    if deck.is_loaded() {
        button
            .on_press(Message::Dj(DjMessage::CloneDeckToOther(index as usize)))
            .into()
    } else {
        button.into()
    }
}

/// The pill that shows which deck has the focus.
///
/// The pill of the deck that has the focus reads "ACTIVE" and wears
/// the colour of the deck; the pill of the other deck reads "FOCUS"
/// and stays quiet.  A click on the pill puts the focus on that deck.
fn focus_pill(state: &AppState, index: u32) -> Element<'_, Message> {
    let focused = state.dj.focused_deck() == index as usize;
    let accent = deck_accent(index);

    button(
        text(if focused { "ACTIVE" } else { "FOCUS" })
            .size(10)
            .color(if focused { TOKENS.background } else { accent }),
    )
    .on_press(Message::Dj(DjMessage::SetFocusedDeck(index as usize)))
    .style(theme::toggle_button_style(focused, accent))
    .width(Length::Fixed(FOCUS_WIDTH))
    .into()
}

/// The row with the beat counter, the bar number and the time of a deck.
///
/// The row carries the times of the track as well: the time that is
/// left and the length of the track.  They stand next to the time of
/// the deck, so the DJ reads the end of the track without looking away
/// from the controls.
pub(super) fn beat_and_time_row(state: &AppState, index: u32) -> Element<'_, Message> {
    row![
        beat_led_strip(state, index),
        bar_readout(state, index),
        track_times(state, index),
        horizontal_space(),
        time_button(state, index),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The remaining time of the track and its length.
///
/// A deck without a track shows two dashes: the deck claims no time it
/// does not know.
fn track_times(state: &AppState, index: u32) -> Element<'_, Message> {
    let (remaining, total) = crate::platter::platter_times(state, index);

    row![
        text(remaining).size(10).color(TOKENS.text_muted),
        text(total).size(10).color(TOKENS.text_subtle),
    ]
    .spacing(6)
    .into()
}

/// The four LEDs that show the beat the deck is on.
fn beat_led_strip(state: &AppState, index: u32) -> Element<'_, Message> {
    let accent = deck_accent(index);
    let deck = state.dj.deck(index);
    let position = deck_beat_position(deck, state.dj.sample_rate());

    let mut leds: Vec<Element<'_, Message>> = Vec::with_capacity(BEATS_PER_BAR as usize);

    for beat in 1..=BEATS_PER_BAR {
        // The downbeat wears the colour of the deck, the other beats the
        // info colour; an LED that is not the beat of the moment stays
        // a quiet dot.
        let lit = position
            .map(|place| place.beat_in_bar == beat)
            .unwrap_or(false);

        let color = if lit {
            if beat == 1 {
                accent
            } else {
                TOKENS.info
            }
        } else {
            TOKENS.surface_raised
        };

        leds.push(
            container(text("").size(6))
                .width(Length::Fixed(LED_SIZE))
                .height(Length::Fixed(LED_SIZE))
                .style(theme::beat_led_style(color))
                .into(),
        );
    }

    row(leds).spacing(4).into()
}

/// The bar and the beat the deck is on: "BAR 017 · 3".
///
/// A deck without a known tempo shows nothing: there is no bar to name.
fn bar_readout(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);

    let label = match deck_beat_position(deck, state.dj.sample_rate()) {
        Some(place) => format!("BAR {:03} · {}", place.bar_number, place.beat_in_bar),
        None => String::new(),
    };

    text(label).size(11).color(TOKENS.text_muted).into()
}

/// The time of the track: the button that switches between the
/// remaining and the elapsed time.
fn time_button(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let rate = state.dj.sample_rate();

    let label = time_label(deck, rate);
    let ending_soon = state.dj.deck_is_ending_soon(index);

    button(text(label).size(13).color(if ending_soon {
        TOKENS.danger
    } else {
        TOKENS.text_bright
    }))
    .on_press(Message::Dj(DjMessage::ToggleTimeDisplay { deck: index }))
    .style(theme::time_button_style(ending_soon))
    .width(Length::Fixed(TIME_WIDTH))
    .into()
}
