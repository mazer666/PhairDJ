// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/mixer.rs — the mixer column of the studio.
//!
//! The mixer stands in the middle of the studio, between the two decks.
//! It carries the meter of the master output, the crossfader with the
//! curve of the session, the gain of the master, the blend and the gain
//! of the cue bus and the panic mute.
//!
//! The column is low on purpose: the blend of the cue bus and its gain
//! stand next to each other, and the curve of the crossfader stands next
//! to the button that centres it.  The room the mixer does not take
//! belongs to the decks and to the quick library.
//!
//! Every colour comes from the token set of the `theme` module.

use iced::widget::{button, column, container, horizontal_space, row, slider, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::dj::DjMessage;
use crate::theme::{self, TOKENS};

use super::crossfader;
use super::ending_alert::ending_alerts;
use super::harmonic_badge;
use super::master_meter::master_meter;
use super::{CUE_MIX_COLUMN_WIDTH, MIXER_BODY_WIDTH, MIXER_CARD_PADDING, MIXER_SPACING};

// ---------------------------------------------------------------------------
// The height of the mixer
// ---------------------------------------------------------------------------

/// The height of the chip that names the mixer.
const CHIP_HEIGHT: f32 = crate::panels::studio::layout::TEXT_HEIGHT + 8.0;

/// The height of the row that carries the badge of the harmonic relation.
///
/// The row carries the badge and the button of the match; the badge is
/// the taller of the two, because it carries a word under its button.
const BADGE_ROW_HEIGHT: f32 = crate::panels::studio::layout::SMALL_BUTTON_HEIGHT
    + crate::panels::studio::layout::SMALL_TEXT_HEIGHT
    + 3.0
    + 8.0;

/// The height of the meter of the master output.
///
/// The meter carries the row of its headline, the two bars with their
/// scale and the row of its LEDs.
const METER_HEIGHT: f32 = 16.0 + 40.0 + 14.0 + 8.0;

/// The height of the crossfader of the mixer.
///
/// The block carries the row of its labels, the row of the fader with
/// the button that centres it, and the row of the curve of the session.
const CROSSFADER_HEIGHT: f32 = 12.0 + 21.0 + 21.0 + 8.0;

/// The height of the gain of the master.
const MASTER_GAIN_HEIGHT: f32 = 12.0 + 16.0 + 4.0;

/// The height of the row of the cue bus.
const CUE_ROW_HEIGHT: f32 = 11.0 + 16.0 + 3.0;

/// The height of the panic mute.
const PANIC_HEIGHT: f32 = crate::panels::studio::layout::BUTTON_HEIGHT;

/// The height of the mixer column.
///
/// The estimate is the sum of the parts of the column: the chip that
/// names the mixer, the badge of the harmonic relation, the button of
/// the match, the meter of the master output, the crossfader, the gain
/// of the master, the row of the cue bus and the panic mute, with the
/// gaps between them and the padding of the card.
///
/// The estimate does not count the alert of a track that ends soon: the
/// alert stands for a few seconds, and the studio grows with it and
/// scrolls then.
///
/// The heights of the rows of text and of the buttons are estimates:
/// they guard the budget of the studio, they do not measure the window.
pub(crate) const MIXER_COLUMN_HEIGHT: f32 = CHIP_HEIGHT
    + BADGE_ROW_HEIGHT
    + BADGE_ROW_HEIGHT
    + METER_HEIGHT
    + CROSSFADER_HEIGHT
    + MASTER_GAIN_HEIGHT
    + CUE_ROW_HEIGHT
    + PANIC_HEIGHT
    + MIXER_SPACING * 8.0
    + MIXER_CARD_PADDING * 2.0;

// ---------------------------------------------------------------------------
// Mixer
// ---------------------------------------------------------------------------

/// The mixer in the middle of the studio.
pub(super) fn mixer_view(state: &AppState) -> Element<'_, Message> {
    let body = column![
        container(text("MIXER").size(12).color(TOKENS.accent))
            .padding(4)
            .style(theme::deck_chip_style(TOKENS.accent)),
        harmonic_badge::harmonic_badge(state),
        harmonic_badge::match_button(state),
        ending_alerts(state),
        master_meter(state),
        crossfader_row(state),
        master_gain_row(state),
        cue_row(state),
        panic_button(state),
    ]
    .spacing(MIXER_SPACING)
    .width(Length::Fixed(MIXER_BODY_WIDTH));

    container(body)
        .padding(MIXER_CARD_PADDING)
        .style(theme::deck_card_style(TOKENS.accent))
        .into()
}

/// The row of the cue bus of the mixer.
///
/// The blend and the gain of the cue bus stand next to each other, so
/// that the mixer stays low and the quick library of the studio stands
/// above the lower edge of the window.
///
/// The blend mixes what the headphones carry between the cued decks and
/// the master output: at the left the headphones carry the cue signal
/// only, at the right the master output only.
///
/// The button next to the fader splits the cue bus: the left channel of
/// the headphones carries the cue signal and the right channel carries
/// the master output, so that the DJ hears the cued deck and the room at
/// the same time.
pub(super) fn cue_row(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    let blend = slider(0.0..=1.0, mixer.cue_mix, move |value| {
        Message::Dj(DjMessage::SetCueMix(value))
    })
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.info))
    .width(Length::Fill);

    let gain = slider(
        0.0..=crate::dj::MAX_CUE_GAIN,
        mixer.cue_gain,
        move |value| Message::Dj(DjMessage::SetCueGain(value)),
    )
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.info))
    .width(Length::Fill);

    let mix = column![
        row![
            text("CUE MIX").size(9).color(TOKENS.text_muted),
            horizontal_space(),
            cue_split_button(state),
            text(format!("{:.0} %", mixer.cue_mix * 100.0))
                .size(9)
                .color(TOKENS.text_muted),
        ]
        .spacing(4),
        blend,
    ]
    .spacing(3)
    .width(Length::Fixed(CUE_MIX_COLUMN_WIDTH));

    let level = column![
        row![
            text("CUE GAIN").size(9).color(TOKENS.text_muted),
            horizontal_space(),
            text(format!("{:.0} %", mixer.cue_gain * 100.0))
                .size(9)
                .color(TOKENS.text_muted),
        ]
        .spacing(4),
        gain,
    ]
    .spacing(3)
    .width(Length::Fill);

    row![mix, level]
        .spacing(8)
        .align_y(Alignment::Start)
        .width(Length::Fill)
        .into()
}

/// The button that splits the cue bus.
///
/// The button sits next to the fader of the cue blend: it is lit while
/// the split runs and quiet while the headphones carry the normal blend
/// of the cue signal and the master signal.
pub(super) fn cue_split_button(state: &AppState) -> Element<'_, Message> {
    let enabled = state.dj.mixer().cue_split_enabled;

    button(text("SPLIT").size(9).color(if enabled {
        TOKENS.background
    } else {
        TOKENS.text_muted
    }))
    .on_press(Message::Dj(DjMessage::ToggleCueSplit))
    .style(theme::cue_split_button_style(enabled))
    .width(Length::Fixed(56.0))
    .into()
}

/// The crossfader of the mixer and the button that centres it.
pub(super) fn crossfader_row(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    let crossfader = slider(0.0..=1.0, mixer.crossfader, move |value| {
        Message::Dj(DjMessage::SetCrossfader { value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.accent))
    .width(Length::Fill);

    let centre = button(text("CENTRE").size(9).color(TOKENS.text_muted))
        .on_press(Message::Dj(DjMessage::ResetCrossfader))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(62.0));

    column![
        row![
            text("A").size(10).color(TOKENS.deck_a),
            horizontal_space(),
            text("CROSSFADER").size(10).color(TOKENS.text_muted),
            horizontal_space(),
            text("B").size(10).color(TOKENS.deck_b),
        ]
        .spacing(6),
        // The button that centres the crossfader stands next to the
        // fader itself, and the curve of the session gets the row under
        // it: the mixer stays low, and the quick library of the studio
        // stands above the lower edge of the window.
        row![centre, crossfader]
            .spacing(8)
            .align_y(Alignment::Center),
        crossfader::curve_selector(state),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

/// The master gain of the mixer.
pub(super) fn master_gain_row(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    let gain = slider(0.0..=1.0, mixer.master_gain, move |value| {
        Message::Dj(DjMessage::SetMasterGain { value })
    })
    .step(0.01_f32)
    .style(theme::slider_style(TOKENS.accent))
    .width(Length::Fill);

    column![
        row![
            text("MASTER").size(10).color(TOKENS.text_muted),
            horizontal_space(),
            text(format!("{:.0} %", mixer.master_gain * 100.0))
                .size(10)
                .color(TOKENS.text_muted),
        ]
        .spacing(6),
        gain,
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

/// The panic mute button.
pub(super) fn panic_button(state: &AppState) -> Element<'_, Message> {
    let mixer = state.dj.mixer();

    button(
        text(if mixer.panic_mute {
            "PANIC MUTE ON"
        } else {
            "PANIC MUTE"
        })
        .size(12)
        .color(if mixer.panic_mute {
            TOKENS.background
        } else {
            TOKENS.danger
        }),
    )
    .on_press(Message::Dj(DjMessage::TogglePanicMute))
    .style(theme::panic_button_style(mixer.panic_mute))
    .width(Length::Fill)
    .into()
}
