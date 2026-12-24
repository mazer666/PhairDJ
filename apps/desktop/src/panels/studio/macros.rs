// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! panels/studio/macros.rs — the strip of the transition macros.
//!
//! The strip is the place where the user records a transition, fires a
//! macro of the store and stops a running replay (MACRO-001, MACRO-007).
//!
//! The panel holds no state of its own: it shows the state of the macro
//! engine of the studio and sends the messages of the studio.  Every
//! colour and every style comes from the token set of the `theme`
//! module.

use iced::widget::{button, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use phairdj_macros::MacroSummary;

use crate::dj::{DjMessage, MacroState};
use crate::theme::{self, TOKENS};

/// The width of the bar that shows the progress of a running replay.
const PROGRESS_WIDTH: f32 = 120.0;

/// The height of the bar that shows the progress of a running replay.
const PROGRESS_HEIGHT: f32 = 8.0;

/// The height of the row of the saved macros.
const CHIPS_HEIGHT: f32 = 30.0;

/// The width of the field that names the macro.
const NAME_FIELD_WIDTH: f32 = 160.0;

/// The strip of the transition macros.
pub fn macro_strip(state: &AppState) -> Element<'_, Message> {
    let macros = state.dj.macros();

    // The chips take the free space of the row, so the status of a
    // running replay always stands at the right edge.
    let body = row![
        title_chip(),
        name_field(macros),
        record_button(macros.is_recording()),
        saved_macros(macros.saved_macros()),
        replay_status(macros),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(body)
        .padding(8)
        .style(theme::card_style())
        .width(Length::Fill)
        .into()
}

/// The field that names the macro that is recorded.
///
/// The name the user types is the name the macro is saved under; an
/// empty field leaves the name to the studio ("Macro N").
fn name_field(macros: &MacroState) -> Element<'_, Message> {
    text_input("Transition name...", macros.macro_name_input())
        .on_input(|name| Message::Dj(DjMessage::MacroNameChanged(name)))
        .style(theme::text_input_style())
        .width(Length::Fixed(NAME_FIELD_WIDTH))
        .into()
}

/// The chip that names the strip.
fn title_chip() -> Element<'static, Message> {
    container(text("TRANSITION MACROS").size(11).color(TOKENS.accent))
        .padding(4)
        .style(theme::deck_chip_style(TOKENS.accent))
        .into()
}

/// The button that starts and stops the recording.
///
/// The button is red while the recorder runs, so that the user sees at
/// a glance that every move of a control is recorded (MACRO-001).
fn record_button(recording: bool) -> Element<'static, Message> {
    let label = if recording { "STOP REC" } else { "REC" };
    let message = if recording {
        DjMessage::StopMacroRecord
    } else {
        DjMessage::StartMacroRecord
    };

    button(text(label).size(11).color(if recording {
        TOKENS.background
    } else {
        TOKENS.danger
    }))
    .on_press(Message::Dj(message))
    .style(theme::danger_button_style(recording))
    .into()
}

/// The chips of the macros of the store.
///
/// A chip fires the macro it names; the small button behind it removes
/// the macro from the store (MACRO-002).
fn saved_macros(summaries: &[MacroSummary]) -> Element<'_, Message> {
    if summaries.is_empty() {
        return container(
            text("no macro saved yet")
                .size(10)
                .color(TOKENS.text_subtle),
        )
        .width(Length::Shrink)
        .into();
    }

    let chips: Vec<Element<'_, Message>> = summaries.iter().map(macro_chip).collect();

    scrollable(row(chips).spacing(6).align_y(Alignment::Center))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::default(),
        ))
        .style(theme::scrollable_style())
        .width(Length::Fill)
        .height(Length::Fixed(CHIPS_HEIGHT))
        .into()
}

/// The chip of one macro of the store.
fn macro_chip(summary: &MacroSummary) -> Element<'_, Message> {
    let label = format!("{}  ({:.0} bars)", summary.name, summary.duration_bars);

    row![
        button(text(label).size(10))
            .on_press(Message::Dj(
                DjMessage::StartMacroReplay(summary.id.clone(),)
            ))
            .style(theme::chip_button_style(false)),
        button(text("x").size(10).color(TOKENS.danger))
            .on_press(Message::Dj(DjMessage::DeleteMacro(summary.id.clone())))
            .style(theme::secondary_button_style()),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

/// The status of a running replay.
///
/// The status names the macro, shows how far the replay has come and
/// offers the button that stops it.  The channels the user has taken
/// over are named as well, so that the live override is visible
/// (MACRO-007).
fn replay_status(macros: &MacroState) -> Element<'_, Message> {
    if !macros.is_replaying() {
        return container(text("")).width(Length::Shrink).into();
    }

    let name = macros.replay_name().unwrap_or("macro");
    let progress = macros.replay_progress();
    let overridden = macros.overridden_channels();
    let label = if macros.is_replay_finished() {
        format!("DONE {name}")
    } else {
        format!("REPLAY {name}")
    };

    let override_note = if overridden.is_empty() {
        container(text("").size(9)).width(Length::Shrink)
    } else {
        container(
            text(format!("HELD BY YOU: {}", overridden.join(", ")))
                .size(9)
                .color(TOKENS.warning),
        )
        .width(Length::Shrink)
    };

    row![
        text(label).size(10).color(TOKENS.info),
        progress_bar(progress),
        text(format!(
            "{:.0} % · {} left",
            progress * 100.0,
            macros.replay_remaining()
        ))
        .size(10)
        .color(TOKENS.text_muted),
        override_note,
        button(text("STOP REPLAY").size(10))
            .on_press(Message::Dj(DjMessage::StopMacroReplay))
            .style(theme::secondary_button_style()),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// The bar that shows how far the replay has come.
fn progress_bar(progress: f32) -> Element<'static, Message> {
    let progress = progress.clamp(0.0, 1.0);
    let filled = PROGRESS_WIDTH * progress;

    container(
        container("")
            .width(Length::Fixed(filled))
            .height(Length::Fixed(PROGRESS_HEIGHT - 2.0))
            .style(theme::accent_bar_style(TOKENS.accent)),
    )
    .width(Length::Fixed(PROGRESS_WIDTH))
    .height(Length::Fixed(PROGRESS_HEIGHT))
    .style(theme::meter_style())
    .into()
}
