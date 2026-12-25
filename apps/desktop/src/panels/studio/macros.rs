// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! panels/studio/macros.rs — the strip of the transition macros.
//!
//! The strip is the place where the user records a transition, fires a
//! macro of the store and stops a running replay (MACRO-001, MACRO-007).
//!
//! A macro can also be *armed* on a deck (MACRO-003): the macro then
//! waits for the next phrase of the track and fires by itself when the
//! playhead of the deck reaches it.  The badge of the armed macro says
//! which macro waits, for which deck and for which boundary; the arming
//! can be taken back at any time.
//!
//! The panel holds no state of its own: it shows the state of the macro
//! engine of the studio and sends the messages of the studio.  Every
//! colour and every style comes from the token set of the `theme`
//! module.

use iced::widget::{button, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message, TextField};
use phairdj_macros::{MacroSummary, TransitionMode};

use crate::dj::{transition_target_deck, DjMessage, MacroState, DECK_B};
use crate::panels::field;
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
        transition_modes(state),
        name_field(macros),
        record_button(macros.is_recording()),
        saved_macros(macros.saved_macros(), state.dj.macro_anchor_deck()),
        armed_badge(state),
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

/// The buttons of the built-in transitions (MACRO-005).
///
/// The three buttons fire the transitions the DJ reaches for most of
/// the time: a smooth blend, a bass swap and an echo out.  A click
/// starts the transition at once; the studio anchors it to the deck
/// that plays, so the transition runs on the beat of the track.
fn transition_modes(state: &AppState) -> Element<'_, Message> {
    let target = transition_target_deck(&state.dj);

    let buttons: Vec<Element<'_, Message>> = [
        (TransitionMode::SmoothBlend, "BLEND"),
        (TransitionMode::EqBassSwap, "EQ SWAP"),
        (TransitionMode::EchoOut, "ECHO OUT"),
    ]
    .into_iter()
    .map(|(mode, label)| {
        button(text(label).size(9).color(TOKENS.text))
            .on_press(Message::Dj(DjMessage::StartTransitionMacro {
                mode,
                target_deck: target,
            }))
            .style(theme::chip_button_style(false))
            .into()
    })
    .collect();

    row![
        text("1-CLICK").size(9).color(TOKENS.text_subtle),
        row(buttons).spacing(4).align_y(Alignment::Center),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

/// The field that names the macro that is recorded.
///
/// The name the user types is the name the macro is saved under; an
/// empty field leaves the name to the studio ("Macro N").
fn name_field(macros: &MacroState) -> Element<'_, Message> {
    field::text_field(
        TextField::MacroName,
        text_input("Transition name...", macros.macro_name_input())
            .on_input(|name| Message::Dj(DjMessage::MacroNameChanged(name)))
            .style(theme::text_input_style())
            .width(Length::Fixed(NAME_FIELD_WIDTH)),
    )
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
/// the macro from the store (MACRO-002).  The second button arms the
/// macro on a deck: the macro then waits for the next phrase of that
/// deck (MACRO-003).
fn saved_macros(summaries: &[MacroSummary], deck: u32) -> Element<'_, Message> {
    if summaries.is_empty() {
        return container(
            text("no macro saved yet")
                .size(10)
                .color(TOKENS.text_subtle),
        )
        .width(Length::Shrink)
        .into();
    }

    let chips: Vec<Element<'_, Message>> = summaries
        .iter()
        .map(|summary| macro_chip(summary, deck))
        .collect();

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
fn macro_chip(summary: &MacroSummary, deck: u32) -> Element<'_, Message> {
    let label = format!("{}  ({:.0} bars)", summary.name, summary.duration_bars);

    row![
        button(text(label).size(10))
            .on_press(Message::Dj(
                DjMessage::StartMacroReplay(summary.id.clone(),)
            ))
            .style(theme::chip_button_style(false)),
        button(text("ARM @ PHRASE").size(9))
            .on_press(Message::Dj(DjMessage::ArmMacroAtPhrase {
                id: summary.id.clone(),
                deck,
            }))
            .style(theme::secondary_button_style()),
        button(text("x").size(10).color(TOKENS.danger))
            .on_press(Message::Dj(DjMessage::DeleteMacro(summary.id.clone())))
            .style(theme::secondary_button_style()),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

/// The badge of the armed macro.
///
/// The badge names the macro that waits, the deck it waits for and the
/// boundary it waits for, so that the DJ knows what is going to happen
/// and can take the arming back (MACRO-003).
fn armed_badge(state: &AppState) -> Element<'_, Message> {
    let Some(armed) = state.dj.armed_macro() else {
        return container(text("")).width(Length::Shrink).into();
    };

    let deck = if armed.deck == DECK_B { "B" } else { "A" };
    let label = format!(
        "ARMED {} · DECK {} · {}",
        armed.macro_name, deck, armed.target_label
    );

    row![
        container(text(label).size(10).color(TOKENS.warning))
            .padding(4)
            .style(theme::deck_chip_style(TOKENS.warning)),
        button(text("CANCEL").size(10))
            .on_press(Message::Dj(DjMessage::CancelArmedMacro))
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
