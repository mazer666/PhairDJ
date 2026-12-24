// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings/stems.rs — the separation model of the studio.
//!
//! The section shows whether the model of the separation is on the
//! machine and offers the button that downloads it.  The download is
//! about 290 MB and it only happens when the user presses the button:
//! a separation never fetches the weights on its own (SEC-002,
//! STEM-002 criterion 4).
//!
//! The file is only used when its SHA-256 digest matches the digest
//! that upstream records (STEM-003); a file that does not match is
//! refused and never loaded.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{stems_model, AppState, Message};
use crate::theme::{self, StatusBadge, TOKENS};

/// The size of the model, as a text for the user.
const MODEL_SIZE_TEXT: &str = "about 290 MB";

/// The stems section of the settings panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let model = stems_model::model_state(state);

    let path_text = model
        .path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "the path of the application is unknown".to_string());

    let notice_text = model.notice.clone().unwrap_or_default();

    let status = row![
        text("Status").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        status_badge(badge_of(&model)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let path = row![
        text("Model file").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        text(path_text).size(11).color(TOKENS.text),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let action = row![
        button(text("Download Stems Model").size(12))
            .on_press(Message::DownloadStemsModel)
            .style(theme::primary_button_style()),
        text(format!(
            "The weights are not shipped with PhairDJ. The download is {MODEL_SIZE_TEXT} and it only starts when you press this button. The file is checked against the SHA-256 digest of the upstream project before it is used."
        ))
        .size(11)
        .color(TOKENS.text_muted),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let progress: Element<'_, Message> = match model.downloading {
        true => text(format!(
            "The model is being downloaded ({:.0} %).",
            model.progress * 100.0
        ))
        .size(11)
        .color(TOKENS.info)
        .into(),
        false => container(text("").size(11)).into(),
    };

    let notice: Element<'_, Message> = match model.notice.is_some() {
        true => text(notice_text).size(11).color(TOKENS.text).into(),
        false => container(text("").size(11)).into(),
    };

    column![status, path, action, progress, notice]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

/// The badge that names the state of the model.
fn status_badge(badge: StatusBadge) -> Element<'static, Message> {
    let text_value = match badge {
        StatusBadge::Warning => "Downloading",
        StatusBadge::Success => "Installed and checked",
        StatusBadge::Danger => "Not installed",
        StatusBadge::Neutral | StatusBadge::Info => "Installed and checked",
    };

    container(text(text_value).size(11).color(badge.color()))
        .padding(6)
        .style(theme::badge_style(badge))
        .into()
}

/// The badge of the state of the model.
///
/// The state of the model decides the colour: a model that is being
/// downloaded needs attention, a model that was checked is good, and a
/// model that is missing is a problem the user has to solve.
fn badge_of(model: &stems_model::ModelState) -> StatusBadge {
    if model.downloading {
        StatusBadge::Warning
    } else if model.installed {
        StatusBadge::Success
    } else {
        StatusBadge::Danger
    }
}
