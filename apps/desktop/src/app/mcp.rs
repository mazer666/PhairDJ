// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/mcp.rs — what the window does with the messages of the agent bridge.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), PLUG-008
//! (agent tool audit), SEC-005 (the access of the agent is explicit).
//!
//! Two rules hold here:
//!
//!   * the grant of the access is the deliberate action of the user: the
//!     bridge refuses every call until one of the three states is chosen
//!     (SEC-005 criterion 1),
//!   * the export of the audit log is a plain text file that belongs to
//!     the user alone (PLUG-008 criterion 3).

use iced::Task;

use crate::app::{AppState, Message};
use crate::mcp::McpAccess;

/// Answer the message that carries the access the user granted.
pub fn handle_access_selected(state: &mut AppState, access: McpAccess) -> Task<Message> {
    // The grant is the deliberate action of the user; the policy of the
    // bridge follows it at once.
    state.mcp.set_access(access);
    Task::none()
}

/// Answer the message that writes the audit log of the agent.
pub fn handle_export_audit_log(state: &mut AppState) -> Task<Message> {
    match state.mcp.export_audit_log() {
        Ok(path) => state.mcp_audit_export = Some(path),
        Err(error) => state.last_error = Some(error),
    }
    Task::none()
}
