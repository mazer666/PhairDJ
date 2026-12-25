// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/panel.rs — the panels the sidebar switches.
//!
//! The panel is the surface the window shows: the studio, the library,
//! the lyrics, the settings and the diagnostics.  The enum lives in its
//! own file, so that the state module of the application stays readable
//! in one go.

/// The panel the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// The performance surface: two decks, the mixer and the library.
    Studio,
    /// The track list, the search field and the import action.
    Library,
    /// The live lyrics of both decks (LYR-001, LYR-002).
    Lyrics,
    /// The resolved paths and the music root editor.
    Settings,
    /// The resolved paths, their state and the application version.
    Diagnostics,
    /// The reference of the keyboard shortcuts.
    ///
    /// The panel is not in the sidebar: the `KEYS` button of the header
    /// and the shortcut `Ctrl+/` open it and close it again.
    Shortcuts,
}

impl Panel {
    /// The short label of the panel button.
    ///
    /// The labels are short on purpose: the buttons of the switcher of
    /// the top bar stand next to each other, and a long label would make
    /// the switcher wider than the window.
    pub fn short_label(self) -> &'static str {
        match self {
            Panel::Studio => "STUDIO",
            Panel::Library => "LIBRARY",
            Panel::Lyrics => "LYRICS",
            Panel::Settings => "SETTINGS",
            Panel::Diagnostics => "DIAG",
            Panel::Shortcuts => "KEYS",
        }
    }

    /// Whether the panel is the reference of the keyboard shortcuts.
    pub fn is_shortcuts(self) -> bool {
        matches!(self, Panel::Shortcuts)
    }
}
