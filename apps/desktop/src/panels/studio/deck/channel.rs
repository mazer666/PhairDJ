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
use crate::panels::labels::{label_padding, one_line};
use crate::theme::{self, TOKENS};

use super::deck_accent;

/// The width of the channel strip.
///
/// The strip carries five columns: the three bands of the equaliser, the
/// filter and the fader of the channel.  Every column has the same
/// width, so the labels under the faders stand under each other and
/// none of them is broken.  The column of the meters stands at the end
/// of the strip.
pub(crate) const CHANNEL_STRIP_WIDTH: f32 = COLUMN_WIDTH * 5.0
    + EQ_COLUMN_SPACING * 2.0
    + STRIP_SPACING * 3.0
    + super::level_meters::METERS_COLUMN_WIDTH;

/// The space between the three bands of the equaliser.
///
/// The bands stand close to each other: the strip is at the inner edge
/// of a deck, next to the mixer, and the room it takes away from the
/// mixer belongs to the mixer.
const EQ_COLUMN_SPACING: f32 = 3.0;

/// The space between the parts of the channel strip.
///
/// The gap keeps the equaliser, the filter, the fader of the channel and
/// the meters apart; the label of a column never touches its neighbour.
const STRIP_SPACING: f32 = 3.0;

/// The height of a fader of the strip.
///
/// The faders of the equaliser, of the filter and of the channel are as
/// high as each other, so that their labels stand on one line and never
/// crowd the platter or the transport of the deck.
pub(crate) const FADER_HEIGHT: f32 = 88.0;

/// The height of the fader of the filter.
///
/// The filter shares its column with the resonance of the filter, so its
/// fader is as high as the faders of the equaliser.
pub(crate) const FILTER_FADER_HEIGHT: f32 = 88.0;

/// The height of the fader of the resonance of the filter.
const RESONANCE_FADER_HEIGHT: f32 = 34.0;

/// The height of the channel strip.
///
/// The strip is as high as its tallest column, the column of the filter:
/// its fader, its label, its read-out, the fader of the resonance, its
/// label and the button that puts the resonance back.
///
/// The heights of the rows of text and of the buttons are estimates:
/// they guard the budget of the studio, they do not measure the window.
pub(crate) const CHANNEL_STRIP_HEIGHT: f32 = FILTER_FADER_HEIGHT
    + crate::panels::studio::layout::SMALL_TEXT_HEIGHT
    + crate::panels::studio::layout::SMALL_TEXT_HEIGHT
    + RESONANCE_FADER_HEIGHT
    + crate::panels::studio::layout::SMALL_TEXT_HEIGHT
    + crate::panels::studio::layout::SMALL_TEXT_HEIGHT
    + crate::panels::studio::layout::SMALL_BUTTON_HEIGHT
    + 2.0 * 2.0;

/// The width of one fader of the strip.
const FADER_WIDTH: f32 = 20.0;

/// The width of one column of the strip.
///
/// The column is wide enough for the label of its fader: **LOW**, **MID**,
/// **HIGH**, **FLT** and **CH** stand on one line and never touch each
/// other.  The column is as narrow as its longest label allows: the
/// strip stands at the inner edge of a deck, next to the mixer, and every
/// pixel of it belongs to the mixer.
const COLUMN_WIDTH: f32 = 32.0;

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
    .spacing(EQ_COLUMN_SPACING);

    // The filter of the deck and the resonance of the filter share one
    // column: the resonance belongs to the filter, and the column is
    // the room both of them need.
    let filter_slider =
        vertical_slider::VerticalSlider::new(-1.0..=1.0, deck.filter, move |value| {
            Message::Dj(DjMessage::SetFilter { deck: index, value })
        })
        .step(0.01_f32)
        .style(theme::slider_style(accent))
        .width(FADER_WIDTH)
        .height(Length::Fixed(FILTER_FADER_HEIGHT));

    // The button that puts the resonance of the filter back to its
    // default: a filter with a wide resonance is hard to get out of.
    let reset_resonance = button(one_line("RST").size(7))
        .on_press(Message::Dj(DjMessage::ResetFilterResonance(index as usize)))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fill);

    let resonance_slider = vertical_slider::VerticalSlider::new(
        crate::dj::MIN_FILTER_RESONANCE..=crate::dj::MAX_FILTER_RESONANCE,
        deck.filter_resonance,
        move |resonance| {
            Message::Dj(DjMessage::SetFilterResonance {
                deck: index,
                resonance,
            })
        },
    )
    .step(0.1_f32)
    .style(theme::slider_style(accent))
    .width(FADER_WIDTH)
    .height(Length::Fixed(RESONANCE_FADER_HEIGHT));

    let filter = column![
        filter_slider,
        one_line("FLT").size(7).color(TOKENS.text_muted),
        text(filter_readout(deck.filter, deck.filter_cutoff_hz))
            .size(7)
            .color(if filter_is_flat(deck.filter, deck.filter_cutoff_hz) {
                TOKENS.text_muted
            } else {
                TOKENS.info
            }),
        resonance_slider,
        one_line("RES").size(7).color(TOKENS.text_muted),
        text(filter_resonance_label(deck.filter_resonance))
            .size(7)
            .color(TOKENS.text_subtle),
        reset_resonance,
    ]
    .spacing(2)
    .align_x(Alignment::Center)
    .width(Length::Fixed(COLUMN_WIDTH));

    // The headphone cue of the channel: the DJ hears the deck in the
    // headphones while the room keeps the program.
    let cue = button(one_line("PFL").size(9).color(if deck.cue_enabled {
        TOKENS.background
    } else {
        TOKENS.text_muted
    }))
    .on_press(Message::Dj(DjMessage::ToggleDeckCue(index as usize)))
    .style(theme::toggle_button_style(deck.cue_enabled, accent))
    .padding(label_padding())
    .width(Length::Fill);

    let fader = column![
        vertical_slider::VerticalSlider::new(0.0..=1.0, deck.fader, move |value| {
            Message::Dj(DjMessage::SetFader { deck: index, value })
        })
        .step(0.01_f32)
        .style(theme::slider_style(accent))
        .width(24.0)
        .height(Length::Fixed(FADER_HEIGHT)),
        one_line("CH").size(8).color(TOKENS.text_muted),
        cue,
    ]
    .spacing(2)
    .align_x(Alignment::Center)
    .width(Length::Fixed(COLUMN_WIDTH));

    row![
        equaliser,
        filter,
        fader,
        super::level_meters::channel_meters(state, index),
    ]
    .spacing(STRIP_SPACING)
    .align_y(Alignment::Start)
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

    let kill = button(one_line("K").size(8))
        .on_press(Message::Dj(DjMessage::ToggleEqKill { deck: index, band }))
        .style(theme::secondary_button_style())
        .padding(label_padding())
        .width(Length::Fill);

    column![
        fader,
        one_line(label).size(8).color(TOKENS.text_muted),
        kill,
        text(crate::dj::eq_gain_label(gain))
            .size(7)
            .color(TOKENS.text_subtle),
    ]
    .spacing(1)
    .align_x(Alignment::Center)
    .width(Length::Fixed(COLUMN_WIDTH))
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

        let mute = button(one_line("M").size(8))
            .on_press(Message::Dj(DjMessage::ToggleStemMute {
                deck: index,
                stem: stem_index,
            }))
            .style(theme::toggle_button_style(deck.is_stem_muted(stem), accent))
            .padding(label_padding())
            .width(Length::Fill);

        faders.push(
            column![
                fader,
                one_line(*name).size(7).color(TOKENS.text_muted),
                mute,
            ]
            .spacing(1)
            .align_x(Alignment::Center)
            .width(Length::Fixed(COLUMN_WIDTH))
            .into(),
        );
    }

    row![row(faders).spacing(3)]
        .spacing(4)
        .align_y(Alignment::Start)
        .width(Length::Fixed(CHANNEL_STRIP_WIDTH))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The width a character of the interface font takes at the size of
    /// the labels of the strip.
    ///
    /// The estimate is deliberately generous: the test guards the strip
    /// against a width that is too small for its longest label, it does
    /// not measure the font.
    const CHARACTER_WIDTH: f32 = 6.0;

    /// The padding the label of a button of the strip carries.
    const LABEL_PADDING: f32 = 8.0;

    #[test]
    fn a_column_is_wide_enough_for_its_label() {
        // The longest label of the strip is the one of the high band of
        // the equaliser.
        let needed = "HIGH".chars().count() as f32 * CHARACTER_WIDTH + LABEL_PADDING;

        assert!(
            COLUMN_WIDTH >= needed,
            "a column of the channel strip is {COLUMN_WIDTH} px wide, but the label needs {needed} px"
        );
    }

    #[test]
    fn the_strip_carries_five_columns_and_the_meters() {
        // The three bands of the equaliser, the filter and the fader of
        // the channel stand in five columns of the same width, and the
        // column of the meters stands behind them.
        let columns = 5.0;
        let gaps = EQ_COLUMN_SPACING * 2.0 + STRIP_SPACING * 3.0;

        assert_eq!(
            CHANNEL_STRIP_WIDTH,
            columns * COLUMN_WIDTH + gaps + super::super::level_meters::METERS_COLUMN_WIDTH,
            "the width of the channel strip does not match its columns"
        );
    }
}
