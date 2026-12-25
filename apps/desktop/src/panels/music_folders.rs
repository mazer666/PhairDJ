// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! panels/music_folders.rs — the music folders of the library.
//!
//! The library of a DJ can have more than one folder (Wave 51).  The
//! panel of the library and the panel of the settings show the same
//! list: every folder is a pill that names the folder and that can be
//! taken out of the library again.
//!
//! The button that opens the native dialog of the system lives next to
//! the pills; the dialog itself is the work of the application module
//! (see `app/folder_picker.rs`).  The button **Clean orphans** removes
//! the tracks that no folder of the library covers any more (Wave 52).
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use std::path::Path;

use iced::widget::{button, container, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::theme::{self, TOKENS};

/// The button that opens the native folder dialog of the system.
///
/// The button carries the name of the action, so that the DJ knows
/// that the system opens a dialog and not a field of the shell.
pub fn add_folder_button() -> Element<'static, Message> {
    button(text("+ Add Folder").size(13))
        .on_press(Message::ChooseMusicFolder)
        .style(theme::primary_button_style())
        .into()
}

/// The button that removes the tracks no music folder covers.
///
/// The button is a small one: it sits in the row of the folders and
/// must not draw the eye away from them.  It carries the name of the
/// action, so that the DJ knows that the tracks leave the library — the
/// audio files stay where they are.
pub fn clean_orphans_button() -> Element<'static, Message> {
    button(text("Clean orphans").size(11).color(TOKENS.text_muted))
        .on_press(Message::CleanOrphanTracks)
        .style(theme::secondary_button_style())
        .into()
}

/// The row of the music folders of the library.
///
/// The row carries the button that opens the dialog, one pill for
/// every folder of the library and the button that removes the tracks
/// no folder covers.
pub fn folders_row(state: &AppState) -> Element<'_, Message> {
    let mut widgets: Vec<Element<'_, Message>> = vec![add_folder_button()];

    for folder in state.music_folders() {
        widgets.push(folder_pill(&folder));
    }

    widgets.push(clean_orphans_button());

    row(widgets).spacing(6).align_y(Alignment::Center).into()
}

/// The pill of one music folder.
///
/// The pill names the folder and carries the button that takes it out
/// of the library.  The tracks of the folder stay in the database of
/// the user; only the folder leaves the list.
fn folder_pill(folder: &Path) -> Element<'static, Message> {
    let remove = button(text("x").size(10).color(TOKENS.text_muted))
        .on_press(Message::RemoveMusicFolder(folder.to_path_buf()))
        .style(theme::secondary_button_style())
        .width(Length::Fixed(24.0));

    let name = text(folder_name(folder)).size(11).color(TOKENS.text);

    container(row![name, remove].spacing(4).align_y(Alignment::Center))
        .padding(4)
        .style(theme::badge_style(theme::StatusBadge::Neutral))
        .into()
}

/// The name of a folder as the DJ knows it.
///
/// The name of the folder is enough for the pill; the whole path is
/// shown in the settings panel, where the DJ wants to read it.
pub fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| folder.to_string_lossy().into_owned())
}
