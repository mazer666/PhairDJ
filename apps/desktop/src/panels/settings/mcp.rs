// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings/mcp.rs — the section of the agent bridge in the
//! settings panel.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), PLUG-008
//! (agent tool audit), SEC-005 (the access of the agent is explicit).
//!
//! The section shows what the agent may do and how many calls were
//! audited.  The grant is the deliberate action of the user: the bridge
//! refuses every call until one of the three states is chosen
//! (SEC-005 criterion 1).
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::mcp::McpAccess;
use crate::theme::{self, TOKENS};

/// The width of one button of the access row.
const ACCESS_CHIP_WIDTH: f32 = 180.0;

/// The section of the MCP agent bridge.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let access = state.mcp.access();

    let choices = McpAccess::ALL
        .into_iter()
        .map(|level| {
            (
                level.label().to_string(),
                access == level,
                Message::McpAccessSelected(level),
            )
        })
        .collect();

    let grant = row![
        text("Access").size(12).color(TOKENS.text_muted),
        horizontal_space(),
        chip_row(choices, ACCESS_CHIP_WIDTH),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let counts = row![
        text("Tools reachable").size(11).color(TOKENS.text_muted),
        text(state.mcp.active_tool_count().to_string())
            .size(11)
            .color(TOKENS.text),
        text("Safe mode").size(11).color(TOKENS.text_muted),
        text(if state.mcp.safe_mode() { "on" } else { "off" })
            .size(11)
            .color(TOKENS.text),
        text("Audited calls").size(11).color(TOKENS.text_muted),
        text(state.mcp.audit_entry_count().to_string())
            .size(11)
            .color(TOKENS.text),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let export = row![
        button(text("Export MCP Audit Log").size(12))
            .on_press(Message::ExportMcpAuditLog)
            .style(theme::primary_button_style()),
        match state.mcp_audit_export.as_ref() {
            Some(path) => text(format!("written to {}", path.display()))
                .size(11)
                .color(TOKENS.text_muted),
            None =>
                text("a plain text file with one line per call; no audio content, no track path")
                    .size(11)
                    .color(TOKENS.text_muted),
        },
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    column![grant, counts, export]
        .spacing(8)
        .width(Length::Fill)
        .into()
}

/// A row of buttons that choose a value.
///
/// The chosen value carries the accent of the interface; the other
/// buttons stay quiet.  The width is the width of one button, so a
/// long label stays readable.
fn chip_row(choices: Vec<(String, bool, Message)>, width: f32) -> Element<'static, Message> {
    let buttons = choices.into_iter().map(|(label, selected, message)| {
        button(text(label).size(11).color(if selected {
            TOKENS.background
        } else {
            TOKENS.text_muted
        }))
        .on_press(message)
        .style(theme::toggle_button_style(selected, TOKENS.accent))
        .width(Length::Fixed(width))
        .into()
    });

    row(buttons).spacing(6).into()
}
