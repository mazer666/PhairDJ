// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings/auto_gain.rs — the auto gain in the settings panel.
//!
//! The section shows the switch of the auto gain and the targets a DJ
//! works with: the club, the stream and the loud room.  The target the
//! user chooses is the loudness the auto gain brings a track to.
//!
//! The colours come from the token set of the `theme` module.

use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Element, Length};

use phairdj_core::config::AUTO_GAIN_PRESETS;

use crate::app::{AppState, AutoGainChange, Message};
use crate::theme::{self, TOKENS};

/// The width of one target button.
const TARGET_WIDTH: f32 = 132.0;

/// The section of the auto gain.
pub fn view(state: &AppState) -> Element<'_, Message> {
    column![switch_row(state), target_row(state), hint(state),]
        .spacing(8)
        .width(Length::Fill)
        .into()
}

/// The switch that turns the auto gain on and off.
fn switch_row(state: &AppState) -> Element<'_, Message> {
    let enabled = state.settings.audio.auto_gain_enabled;

    let button = button(
        text(if enabled {
            "AUTO GAIN ON"
        } else {
            "AUTO GAIN OFF"
        })
        .size(11)
        .color(if enabled {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }),
    )
    .on_press(Message::AutoGainChanged(Box::new(AutoGainChange::Enabled(
        !enabled,
    ))))
    .style(theme::toggle_button_style(enabled, TOKENS.accent))
    .width(Length::Fixed(TARGET_WIDTH));

    row![text("Auto gain").size(12).color(TOKENS.text_muted), button,]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

/// The buttons that choose the target loudness.
fn target_row(state: &AppState) -> Element<'_, Message> {
    let target = state.settings.audio.auto_gain_target_lufs;

    let buttons = AUTO_GAIN_PRESETS.iter().enumerate().map(|(index, preset)| {
        let selected = (preset.target_lufs - target).abs() < f32::EPSILON;

        button(text(preset.label).size(11).color(if selected {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(Message::AutoGainChanged(Box::new(AutoGainChange::Target(
            index,
        ))))
        .style(theme::toggle_button_style(selected, TOKENS.accent))
        .width(Length::Fixed(TARGET_WIDTH))
        .into()
    });

    row![
        text("Target").size(12).color(TOKENS.text_muted),
        row(buttons).spacing(6),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// The line that tells the user what the auto gain does.
fn hint(state: &AppState) -> Element<'_, Message> {
    let target = state.settings.audio.auto_gain_target_lufs;

    container(
        text(format!(
            "A track is matched to {target:.1} LUFS when it is loaded onto a deck; \
             the peak of the track stays {headroom:.1} dB below full scale.",
            headroom = state.settings.audio.auto_gain_headroom_dbfs,
        ))
        .size(11)
        .color(TOKENS.text_muted),
    )
    .into()
}
