// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! view.rs — the layout of the window.
//!
//! The window has three parts: a header with the status line, a sidebar
//! that switches between the panels and the panel itself.  Every panel
//! lives in its own module under `panels/`.
//!
//! All colours and all widget styles come from the token set of the
//! `theme` module; this file never names a colour of its own.

use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{status_summary, AppState, Message, Panel};
use crate::panels;
use crate::theme::{self, TOKENS};

/// The whole window.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let header = container(header_row(state))
        .padding(14)
        .style(theme::header_style())
        .width(Length::Fill);

    let sidebar = container(sidebar_column(state))
        .padding(10)
        .style(theme::card_style())
        .width(Length::Fixed(196.0));

    let content = container(panel_content(state))
        .padding(16)
        .style(theme::card_style())
        .width(Length::Fill)
        .height(Length::Fill);

    container(
        column![header, row![sidebar, content].spacing(16)]
            .spacing(16)
            .padding(16),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// The header of the window: the name, the decks and the status line.
fn header_row(state: &AppState) -> Element<'_, Message> {
    let title = column![
        text("PhairDJ").size(24).color(TOKENS.text_bright),
        text("DJ studio").size(11).color(TOKENS.text_muted),
    ]
    .spacing(2);

    let decks = row![
        deck_chip("DECK A", TOKENS.deck_a),
        deck_chip("DECK B", TOKENS.deck_b),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let status = status_line(state);

    row![
        title,
        horizontal_space(),
        decks,
        midi_badge(state),
        recording_badge(state),
        horizontal_space(),
        shortcuts_button(state),
        status
    ]
    .spacing(16)
    .align_y(Alignment::Center)
    .into()
}

/// The button that opens the reference of the keyboard shortcuts.
///
/// The button is lit while the reference is open, so that the DJ sees
/// that the keys he presses belong to another panel.
fn shortcuts_button(state: &AppState) -> Element<'_, Message> {
    let open = state.panel.is_shortcuts();

    button(text("KEYS").size(11))
        .on_press(Message::ToggleShortcuts)
        .style(theme::chip_button_style(open))
        .width(Length::Fixed(64.0))
        .into()
}

/// The badge that names the master mix recorder.
///
/// The badge appears while a recording runs: it carries the running
/// time of the recording, so that the state of the recorder is visible
/// in every panel.
fn recording_badge(state: &AppState) -> Element<'_, Message> {
    let recording = state.dj.recording();

    if !recording.active {
        return text("").size(10).into();
    }

    container(
        text(crate::dj::recording_button_label(recording))
            .size(10)
            .color(TOKENS.danger),
    )
    .padding(4)
    .style(theme::badge_style(theme::StatusBadge::Danger))
    .into()
}

/// The badge that names the MIDI controller of the session.
///
/// The badge carries the state of the MIDI subsystem: the name of the
/// connected device, the reason of the last error or the plain fact that
/// no device is connected.
fn midi_badge(state: &AppState) -> Element<'_, Message> {
    let (label, badge) = match (state.midi.connected(), state.midi.last_error()) {
        (Some(device), _) => (
            format!("MIDI: {}", device.name),
            theme::StatusBadge::Success,
        ),
        (None, Some(error)) => (format!("MIDI: {error}"), theme::StatusBadge::Danger),
        (None, None) => ("MIDI: no device".to_string(), theme::StatusBadge::Neutral),
    };

    container(text(label).size(10).color(badge.color()))
        .padding(4)
        .style(theme::badge_style(badge))
        .into()
}

/// The status line of the header.
fn status_line(state: &AppState) -> Element<'_, Message> {
    let summary = text(status_summary(state))
        .size(11)
        .color(TOKENS.text_muted);

    match state.last_error.as_ref() {
        Some(error) => row![
            summary,
            container(text("error").size(11).color(TOKENS.danger))
                .padding(4)
                .style(theme::badge_style(theme::StatusBadge::Danger)),
            text(error.as_str()).size(11).color(TOKENS.text_muted),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
        None => summary.into(),
    }
}

/// The chip that names a deck and carries the colour of that deck.
fn deck_chip(label: &'static str, color: iced::Color) -> Element<'static, Message> {
    container(text(label).size(10).color(color))
        .padding(4)
        .style(theme::deck_chip_style(color))
        .into()
}

/// The sidebar with the panel buttons.
fn sidebar_column(state: &AppState) -> Element<'_, Message> {
    column![
        text("Panels").size(11).color(TOKENS.text_muted),
        panel_button(state, Panel::Studio),
        panel_button(state, Panel::Library),
        panel_button(state, Panel::Lyrics),
        panel_button(state, Panel::Settings),
        panel_button(state, Panel::Diagnostics),
    ]
    .spacing(8)
    .width(Length::Fill)
    .into()
}

/// A button that switches to a panel.
///
/// The panel that is open is marked with the accent bar and the accent
/// border; the other panels stay quiet.
fn panel_button(state: &AppState, panel: Panel) -> Element<'_, Message> {
    let active = state.panel == panel;

    let button = button(text(panel.label()).size(13))
        .on_press(Message::SelectPanel(panel))
        .style(theme::sidebar_button_style(active))
        .width(Length::Fill);

    if !active {
        return button.into();
    }

    row![
        container("")
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(22.0))
            .style(theme::accent_bar_style(TOKENS.accent)),
        button,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// The panel the window shows.
fn panel_content(state: &AppState) -> Element<'_, Message> {
    match state.panel {
        Panel::Studio => panels::studio::view(state),
        Panel::Library => panels::library::view(state),
        Panel::Lyrics => panels::lyrics::view(state),
        Panel::Settings => panels::settings::view(state),
        Panel::Diagnostics => panels::diagnostics::view(state),
        Panel::Shortcuts => panels::shortcuts::view(state),
    }
}
