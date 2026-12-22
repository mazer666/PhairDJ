// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! view.rs — the layout of the window.
//!
//! The window has three parts: a header with the status line, a sidebar
//! that switches between the panels and the panel itself.  Every panel
//! lives in its own module under `panels/`.

use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{status_summary, AppState, Message, Panel};
use crate::panels;

/// The whole window.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let header = row![
        text("PhairDJ").size(26),
        horizontal_space(),
        text(status_summary(state)).size(12),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let sidebar = column![
        panel_button(Panel::Library),
        panel_button(Panel::Settings),
        panel_button(Panel::Diagnostics),
    ]
    .spacing(8)
    .width(Length::Fixed(170.0));

    let content = match state.panel {
        Panel::Library => panels::library::view(state),
        Panel::Settings => panels::settings::view(state),
        Panel::Diagnostics => panels::diagnostics::view(state),
    };

    container(column![header, row![sidebar, content].spacing(16)].spacing(12))
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// A button that switches to a panel.
fn panel_button(panel: Panel) -> Element<'static, Message> {
    button(panel.label())
        .on_press(Message::SelectPanel(panel))
        .width(Length::Fill)
        .into()
}
