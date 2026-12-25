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
//!
//! # The gesture of the mouse
//!
//! The guard stands and falls with the mouse of the DJ, and the mouse
//! speaks with two voices: the press of the button and the click it
//! causes.  The two travel over two different paths of `iced` — the
//! press over the subscription of the window, the click over the tree
//! of the widgets — and the window cannot know which of the two
//! arrives first.
//!
//! The window therefore does not guess the order.  It keeps the state
//! of the gesture ([`MouseGesture`]) and pairs the two voices with
//! it:
//!
//!   * a press that arrives after the click of a field belongs to that
//!     click: the field keeps the keyboard, whatever the order of the
//!     two messages is;
//!   * a press that arrives on its own takes the keyboard back to the
//!     studio: the DJ does something else than typing now;
//!   * a release ends the gesture and never takes the keyboard away
//!     from a field on its own.
//!
//! # The constraint of iced 0.13
//!
//! `iced` 0.13 keeps the focus of a text field in the state of the
//! widget: [`iced::widget::text_input::State::is_focused`] is the only
//! answer to the question "does this field have the focus?".  That
//! state lives in the tree of the widgets, and the tree is the tree of
//! the runtime:
//!
//!   * `iced::application` (the builder the shell uses) hands the
//!     window no tree at all — the application sees a state and a
//!     message, and nothing else;
//!   * `iced::advanced::Application` would hand over the tree, but it
//!     is a different application type with its own life cycle, its own
//!     subscription handling and its own `run`;
//!   * `text_input` has no builder that takes a state from outside
//!     (`TextInput::state` does not exist in 0.13), so the shell cannot
//!     keep the state of a field in its own state;
//!   * and there is no task that answers the question: `iced` offers
//!     `widget::focus_next` and `widget::focus_previous`, but nothing
//!     that reports the focus of a widget.
//!
//! The window therefore cannot ask "has this field the focus?" and
//! cannot be told the answer by a task.  What it can do is the next
//! best thing, and it does it in two parts:
//!
//!   1. every field carries a stable identity
//!      ([`id_of`]), so that the tree of `iced` knows one field from
//!      another and a future version of the shell can ask for the focus
//!      of a field by its identity;
//!   2. every field reports the click of the DJ (see
//!      `crate::panels::field`), and the click arms the guard right
//!      away — before the first character is typed.  The guard stands
//!      from the click on, not from the first letter on.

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

// The name of the field in the tree of the widgets.
//
// The name is the identity of the field: two fields with the same name
// are one widget.  The name of a field of a hot cue carries the deck,
// so that the two decks carry two fields.
impl TextField {
    /// The stable name of the field.
    pub fn name(&self) -> String {
        match self {
            TextField::QuickLibrarySearch => String::from("quick_library_search"),
            TextField::LibrarySearch => String::from("library_search"),
            TextField::ManualCrateName => String::from("manual_crate_name"),
            TextField::MacroName => String::from("macro_name"),
            TextField::HotCueLabel { deck } => format!("hot_cue_label.deck_{deck}"),
            TextField::BpmMin => String::from("bpm_min"),
            TextField::BpmMax => String::from("bpm_max"),
            TextField::MusicRoot => String::from("music_root"),
            TextField::ShortcutsSearch => String::from("shortcuts_search"),
        }
    }
}

/// The phase of the mouse gesture of the window.
///
/// The gesture is the answer to the question "does the mouse do
/// something at the moment?".  The window keeps the phase in its
/// state, so that the guard of the typing does not depend on the order
/// in which the messages of the mouse arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseGesture {
    /// The mouse does nothing at the moment.
    #[default]
    Idle,
    /// The mouse button is down and the gesture waits for its click.
    Pressed,
    /// The click of the gesture is there and its press is still on its
    /// way.
    ///
    /// The phase says that the click of a text field arrived before the
    /// press that caused it.  The press that comes next belongs to this
    /// gesture and must not take the keyboard away from the field.
    ClickWaitingForPress,
    /// The mouse button came up and the gesture is over.
    Released,
}

/// The identity of the widget of a field.
///
/// Every text field of the shell carries this identity, so that the tree
/// of `iced` knows one field from another.
pub fn id_of(field: TextField) -> iced::widget::text_input::Id {
    iced::widget::text_input::Id::new(field.name())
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

/// The mouse button was pressed.
///
/// The press begins a gesture.  The keyboard belongs to the studio
/// again: the DJ does something else than typing.  A field that the DJ
/// clicks into takes the keyboard back (see [`field_clicked`]).
///
/// A press that answers a click which arrived before it belongs to the
/// same gesture: the field keeps the keyboard.  The window does not
/// know which of the two messages comes first, so it pairs them
/// instead of assuming an order.
pub fn mouse_pressed(state: &mut AppState) {
    if state.mouse_gesture == MouseGesture::ClickWaitingForPress {
        // The press belongs to the click that is already there: the
        // field of the click keeps the keyboard.
        state.mouse_gesture = MouseGesture::Pressed;
        return;
    }

    state.mouse_gesture = MouseGesture::Pressed;
    state.typing_field = None;
}

/// The DJ clicked into a text field.
///
/// The field takes the keyboard of the DJ from the click on: the
/// shortcuts of the studio wait for him.
///
/// The click belongs to the gesture of the mouse.  When the press of
/// the gesture is still on its way, the window remembers that: the
/// press that comes next belongs to this click and must not take the
/// keyboard away again.
pub fn field_clicked(state: &mut AppState, field: TextField) {
    state.typing_field = Some(field);

    if state.mouse_gesture != MouseGesture::Pressed {
        state.mouse_gesture = MouseGesture::ClickWaitingForPress;
    }
}

/// The mouse button was let go of.
///
/// The gesture is over.  The release does not take the keyboard away
/// from a field on its own: the press does that, and the press of a
/// gesture that ends in a field is answered by the click of the field.
pub fn mouse_released(state: &mut AppState) {
    state.mouse_gesture = MouseGesture::Released;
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
/// again.  The release of the mouse button ends the gesture.  Every
/// other event of the window belongs to the drop of a file or to the
/// drag of a track and is left alone.
pub fn window_event_message(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<super::Message> {
    match event {
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)) => {
            Some(super::Message::MousePressed)
        }
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(_)) => {
            Some(super::Message::MouseReleased)
        }
        _ => None,
    }
}
