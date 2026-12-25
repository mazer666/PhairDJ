// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/shortcuts.rs — the reference of the keyboard shortcuts.
//!
//! The reference is a panel of the window: the `KEYS` button of the
//! header and the shortcut `Ctrl+/` open it and close it again.
//!
//! The panel the DJ came from is remembered, so that closing the
//! reference brings him back to the panel he was working in.

use super::{AppState, Panel};

/// Open or close the reference of the keyboard shortcuts.
///
/// The window shows the reference when it is closed and the panel the
/// DJ was working in when it is open.
pub fn toggle(state: &mut AppState) {
    if state.panel.is_shortcuts() {
        state.panel = state.panel_before_shortcuts;
        return;
    }

    state.panel_before_shortcuts = state.panel;
    state.panel = Panel::Shortcuts;
}

/// Open the reference of the keyboard shortcuts.
///
/// The panel the DJ came from is remembered, so that the reference
/// closes back to it.
pub fn open(state: &mut AppState) {
    if state.panel.is_shortcuts() {
        return;
    }

    state.panel_before_shortcuts = state.panel;
    state.panel = Panel::Shortcuts;
}
