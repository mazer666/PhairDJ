// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/typing.rs — the guard that keeps the keyboard with the DJ while he types.
//!
//! The studio has many shortcuts: play, cue, loop, the pads of the
//! sampler, the hot cues of a deck.  A DJ who types in a text field must
//! not set the studio in motion by accident — while he types, the keys
//! of the keyboard belong to his field and not to the studio.
//!
//! `iced` gives the keys of a text field to the field itself, so a
//! character never reaches the window: the window never sees the letter
//! the DJ types.  The keys that carry no text do reach it — `F5`,
//! `Escape`, `Ctrl+1` — and those are the keys the guard stops.
//!
//! The guard is a part of the state of the window: the field that has
//! the keyboard is named, and the window answers a key press with
//! nothing while the guard stands.
//!
//! The guard stands from the first character of the DJ until he leaves
//! the field:
//!
//!   * the escape key gives the keyboard back to the studio;
//!   * a field that is sent (the name of a hot cue, the name of a
//!     manual crate) gives the keyboard back;
//!   * a panel that is changed gives the keyboard back;
//!   * the mouse gives the keyboard back: a DJ who takes the mouse does
//!     something else now, and the next character he types takes the
//!     keyboard again.
//!
//! The guard is a heuristic and not the focus of a widget: `iced` keeps
//! the focus of a text field inside the tree of its widgets, and the
//! window cannot ask it.  The window therefore knows the field from the
//! message of the field itself, which is the honest answer to the
//! question "does the DJ type at the moment?".

use super::{AppState, Panel};

/// The text field that has the keyboard of the DJ.
///
/// Every field of the shell that takes text is named here, so that the
/// guard knows which field the DJ types in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    /// The search field of the quick library in the studio.
    QuickLibrarySearch,
    /// The search field of the library panel.
    LibrarySearch,
    /// The field that names a new manual crate.
    ManualCrateName,
    /// The field that names a macro of the transition rack.
    MacroName,
    /// The field that renames a hot cue of a deck.
    ///
    /// The value carries the deck the pad stands on: 0 = deck A,
    /// 1 = deck B.
    HotCueLabel {
        /// The deck the hot cue belongs to.
        deck: u32,
    },
    /// The field that carries the lower bound of the tempo.
    BpmMin,
    /// The field that carries the upper bound of the tempo.
    BpmMax,
    /// The field that carries the music folder.
    MusicRoot,
    /// The search field of the reference of the keyboard shortcuts.
    ShortcutsSearch,
}

/// The keyboard belongs to the field from now on.
///
/// The field takes the keyboard with the first character of the DJ: the
/// shortcuts of the studio wait until he leaves the field.
pub fn begin(state: &mut AppState, field: TextField) {
    state.typing_field = Some(field);
}

/// The keyboard belongs to the studio again.
///
/// The guard stands no more: the next key press is a shortcut of the
/// studio again.
pub fn end(state: &mut AppState) {
    state.typing_field = None;
}

/// Whether the keyboard belongs to a text field of the DJ.
pub fn active(state: &AppState) -> bool {
    state.typing_field.is_some()
}

/// The search field of the panel that stands open.
///
/// The studio shows the quick library, the library panel shows the
/// table of the tracks; both carry a search field, and both drive the
/// same filter of the list.
pub fn search_field(panel: Panel) -> TextField {
    match panel {
        Panel::Studio => TextField::QuickLibrarySearch,
        _ => TextField::LibrarySearch,
    }
}

/// The message of an event of the window.
///
/// The function listens for the mouse: a DJ who takes the mouse does
/// something else than typing, and the keyboard belongs to the studio
/// again.  Every other event of the window belongs to the drop of a
/// file or to the drag of a track and is left alone.
pub fn window_event_message(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<super::Message> {
    match event {
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)) => {
            Some(super::Message::MousePressed)
        }
        _ => None,
    }
}
