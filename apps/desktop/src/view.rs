// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! view.rs — the layout of the window.
//!
//! The window has two parts: a slim top bar and the panel itself.  The
//! sidebar of the earlier versions is gone: it took 196 pixels of the
//! width of the window away from the studio, and the studio is the place
//! where the DJ works.  The panels now stand in a segmented switcher in
//! the top bar, so the window gives every pixel to the panel that is
//! open.
//!
//! All colours and all widget styles come from the token set of the
//! `theme` module; this file never names a colour of its own.

use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message, Panel};
use crate::dj::DjMessage;
use crate::panels;
use crate::theme::{self, TOKENS};

/// The height of the top bar of the window.
///
/// The bar carries one row of controls; it stays slim, so that the panel
/// below it gets the room.
pub const TOOLBAR_HEIGHT: f32 = 44.0;

/// The padding of the window around its parts.
///
/// The padding keeps the bar and the panel off the edge of the screen.
pub const WINDOW_PADDING: f32 = 8.0;

/// The gap between the toolbar and the panel.
pub const PANEL_SPACING: f32 = 8.0;

/// The padding of the panel around its content.
pub const PANEL_PADDING: f32 = 10.0;

/// The whole window.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let toolbar = container(top_toolbar(state))
        .padding(iced::padding::Padding::new(12.0).top(7.0).bottom(7.0))
        .style(theme::header_style())
        .width(Length::Fill)
        .height(Length::Fixed(TOOLBAR_HEIGHT));

    let content = container(panel_content(state))
        .padding(PANEL_PADDING)
        .style(theme::card_style())
        .width(Length::Fill)
        .height(Length::Fill);

    container(column![toolbar, content].spacing(PANEL_SPACING))
        .padding(WINDOW_PADDING)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The top bar of the window.
///
/// The bar has three parts: the state of the session on the left, the
/// name of the application in the middle and the switcher of the panels
/// on the right.
fn top_toolbar(state: &AppState) -> Element<'_, Message> {
    row![
        session_group(state),
        horizontal_space(),
        title(),
        horizontal_space(),
        panel_group(state),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

/// The name of the application.
fn title() -> Element<'static, Message> {
    text("PhairDJ").size(18).color(TOKENS.text_bright).into()
}

/// The state of the session on the left of the top bar.
///
/// The group carries the recorder, the quantize of the deck that has the
/// focus, the MIDI controller and the deck that has the focus.
fn session_group(state: &AppState) -> Element<'_, Message> {
    row![
        recording_pill(state),
        quantize_pill(state),
        midi_badge(state),
        deck_focus(state),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// The pill that starts and stops the recording of the master mix.
///
/// The pill is lit while a recording runs, so that the state of the
/// recorder is visible in every panel.
fn recording_pill(state: &AppState) -> Element<'_, Message> {
    let recording = state.dj.recording();
    let label = if recording.active { "STOP REC" } else { "REC" };

    button(text(label).size(10))
        .on_press(Message::Dj(DjMessage::ToggleRecording))
        .style(theme::danger_button_style(recording.active))
        .width(Length::Fixed(72.0))
        .into()
}

/// The pill that switches the quantize of the deck that has the focus.
///
/// The quantize belongs to the deck the DJ works with, so the pill in the
/// top bar always speaks for the deck that has the focus.
fn quantize_pill(state: &AppState) -> Element<'_, Message> {
    let deck = state.dj.focused_deck() as u32;
    let active = state.dj.deck(deck).quantize_enabled;

    button(text("Q").size(11))
        .on_press(Message::Dj(DjMessage::ToggleQuantize { deck }))
        .style(theme::chip_button_style(active))
        .width(Length::Fixed(28.0))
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
        (None, None) => ("MIDI: none".to_string(), theme::StatusBadge::Neutral),
    };

    container(text(label).size(10).color(badge.color()))
        .padding(4)
        .style(theme::badge_style(badge))
        .into()
}

/// The indicator of the deck that has the focus.
///
/// The two chips carry the colour of their deck; the deck that has the
/// focus is lit.  The chips also move the focus, so the DJ can reach the
/// deck he works with without the keyboard.
fn deck_focus(state: &AppState) -> Element<'_, Message> {
    let focused = state.dj.focused_deck();

    row![
        focus_chip("A", TOKENS.deck_a, focused == 0),
        focus_chip("B", TOKENS.deck_b, focused == 1),
    ]
    .spacing(4)
    .into()
}

/// A chip of the focus indicator.
fn focus_chip(label: &'static str, color: iced::Color, active: bool) -> Element<'static, Message> {
    let deck = if label == "A" { 0 } else { 1 };

    button(
        text(label)
            .size(11)
            .color(if active { color } else { TOKENS.text_muted }),
    )
    .on_press(Message::Dj(DjMessage::SetFocusedDeck(deck)))
    .style(theme::chip_button_style(active))
    .width(Length::Fixed(26.0))
    .into()
}

/// The switcher of the panels on the right of the top bar.
///
/// The switcher is a row of pills; the panel that is open is lit.  The
/// reference of the shortcuts is not a panel of its own: its pill opens
/// the reference over the panel the DJ works in and closes it again.
fn panel_group(state: &AppState) -> Element<'_, Message> {
    row![
        panel_pill(state, Panel::Studio),
        panel_pill(state, Panel::Library),
        panel_pill(state, Panel::Lyrics),
        panel_pill(state, Panel::Settings),
        shortcuts_pill(state),
        panel_pill(state, Panel::Diagnostics),
        track_count(state),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .into()
}

/// A pill of the switcher of the panels.
fn panel_pill<'a>(state: &'a AppState, panel: Panel) -> Element<'a, Message> {
    let active = state.panel == panel;

    button(text(panel.short_label()).size(10))
        .on_press(Message::SelectPanel(panel))
        .style(theme::chip_button_style(active))
        .width(Length::Fixed(72.0))
        .into()
}

/// The pill of the reference of the keyboard shortcuts.
///
/// The pill is lit while the reference is open, so that the DJ sees that
/// the keys he presses belong to another panel.
fn shortcuts_pill(state: &AppState) -> Element<'_, Message> {
    let open = state.panel.is_shortcuts();

    button(text("KEYS").size(10))
        .on_press(Message::ToggleShortcuts)
        .style(theme::chip_button_style(open))
        .width(Length::Fixed(60.0))
        .into()
}

/// The number of tracks the library holds.
///
/// The number is the one of the database, not the one of the list that is
/// filtered: it tells the DJ how big his collection is.
fn track_count(state: &AppState) -> Element<'_, Message> {
    container(
        text(format!("{} TRACKS", state.track_count))
            .size(10)
            .color(TOKENS.text_muted),
    )
    .padding(4)
    .style(theme::badge_style(theme::StatusBadge::Neutral))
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

/// The height the top bar takes from the window.
///
/// The panels use the value to work out how much room they have; the
/// height is a constant, so that the panels and the bar cannot drift
/// apart.
#[cfg(test)]
pub const fn toolbar_height() -> f32 {
    TOOLBAR_HEIGHT
}
