// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings.rs — the resolved paths and the music root editor.
//!
//! The panel shows where the application reads and writes its files and
//! lets the user change the music root.  A broken configuration is
//! reported here; it never stops the application.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::theme::{self, StatusBadge, TOKENS};

/// The settings panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let editor = container(
        row![
            text("Music folder").size(12).color(TOKENS.text_muted),
            text_input("~/Music", state.music_root_input.as_str())
                .on_input(Message::MusicRootChanged)
                .style(theme::text_input_style())
                .width(Length::Fill),
            button(text("Save").size(13))
                .on_press(Message::SaveSettings)
                .style(theme::primary_button_style()),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(10)
    .style(theme::toolbar_style())
    .width(Length::Fill);

    let paths = column![
        path_row(
            "Music root".to_string(),
            format!(
                "{} (present: {})",
                state.music_root.display(),
                if state.music_root_present {
                    "yes"
                } else {
                    "no"
                }
            ),
        ),
        path_row(
            "Library database".to_string(),
            state
                .diagnostics
                .library_database_path
                .display()
                .to_string(),
        ),
        path_row(
            "Cache root".to_string(),
            state.cache_root.display().to_string(),
        ),
        path_row(
            "User settings".to_string(),
            state.settings_path.display().to_string(),
        ),
    ]
    .spacing(4);

    let mut parts: Vec<Element<'_, Message>> = vec![
        text("Paths").size(15).color(TOKENS.text_bright).into(),
        paths.into(),
        text("Music folder")
            .size(15)
            .color(TOKENS.text_bright)
            .into(),
        editor.into(),
    ];

    if let Some(notice) = state.settings_notice.as_ref() {
        parts.push(text(notice.as_str()).size(12).color(TOKENS.text).into());
    }

    if !state.warnings.is_empty() {
        parts.push(text("Warnings").size(15).color(TOKENS.text_bright).into());
        parts.push(warning_list(state));
    }

    column(parts).spacing(10).width(Length::Fill).into()
}

/// One line of the path list.
fn path_row(label: String, value: String) -> Element<'static, Message> {
    row![
        container(text(label).size(12).color(TOKENS.text_muted)).width(Length::Fixed(160.0)),
        text(value).size(12).color(TOKENS.text),
    ]
    .spacing(8)
    .into()
}

/// The list of warnings about the configuration.
fn warning_list(state: &AppState) -> Element<'_, Message> {
    let warnings = column(
        state
            .warnings
            .iter()
            .map(|warning| {
                row![
                    container(text("warning").size(10).color(TOKENS.warning))
                        .padding(3)
                        .style(theme::badge_style(StatusBadge::Warning)),
                    text(warning.as_str()).size(12).color(TOKENS.text),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            })
            .collect::<Vec<Element<'_, Message>>>(),
    )
    .spacing(4);

    container(warnings)
        .padding(10)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into()
}
