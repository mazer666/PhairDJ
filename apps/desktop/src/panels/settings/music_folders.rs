// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! panels/settings/music_folders.rs — the editor of the music folders.
//!
//! The editor carries the field of the music root, the button that
//! opens the native dialog of the system and the list of the other
//! folders of the library (Wave 51).
//!
//! The DJ can still type the path of a folder; the dialog is the
//! comfortable way to get to the folder and not the only one.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message, TextField};
use crate::panels::field;
use crate::theme::{self, TOKENS};

/// The editor of the music folders of the library.
pub fn editor(state: &AppState) -> Element<'_, Message> {
    let root = root_field(state);
    let others = other_folders(state);

    column![root, others].spacing(6).width(Length::Fill).into()
}

/// The field of the music root.
///
/// The field carries the button that opens the native dialog of the
/// system: the DJ does not have to know the path of his folder.
fn root_field(state: &AppState) -> Element<'_, Message> {
    container(
        row![
            text("Music folder").size(12).color(TOKENS.text_muted),
            field::text_field(
                TextField::MusicRoot,
                text_input("~/Music", state.music_root_input.as_str())
                    .on_input(Message::MusicRootChanged)
                    .style(theme::text_input_style())
                    .width(Length::Fill),
            ),
            button(text("Browse ...").size(13))
                .on_press(Message::ChooseMusicFolder)
                .style(theme::secondary_button_style()),
            button(text("Save").size(13))
                .on_press(Message::SaveSettings)
                .style(theme::primary_button_style()),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(10)
    .style(theme::toolbar_style())
    .width(Length::Fill)
    .into()
}

/// The list of the other music folders of the library.
///
/// Every folder of the list is a row that names the whole path of the
/// folder and that carries the button that takes the folder out of the
/// library.  The list is empty when the library has one folder only.
fn other_folders(state: &AppState) -> Element<'_, Message> {
    let folders: Vec<PathBuf> = state.settings.library.music_roots.clone();

    if folders.is_empty() {
        return text("No other music folder is configured.")
            .size(11)
            .color(TOKENS.text_muted)
            .into();
    }

    let mut rows: Vec<Element<'_, Message>> = Vec::new();

    for folder in &folders {
        rows.push(folder_row(folder));
    }

    container(column(rows).spacing(4))
        .padding(8)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into()
}

/// The row of one other music folder.
fn folder_row(folder: &Path) -> Element<'static, Message> {
    let remove = button(text("Remove").size(11))
        .on_press(Message::RemoveMusicFolder(folder.to_path_buf()))
        .style(theme::secondary_button_style());

    container(
        row![
            text(folder.to_string_lossy().to_string())
                .size(11)
                .color(TOKENS.text),
            remove,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(6)
    .width(Length::Fill)
    .into()
}
