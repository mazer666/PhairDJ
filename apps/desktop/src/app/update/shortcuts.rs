// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/update/shortcuts.rs — the answers to the messages of the keyboard.
//!
//! The module carries the shortcuts of the studio: a key press that the
//! map of the window resolves to an intent, the reference of the
//! shortcuts and the rebinding that waits for a key.
//!
//! The rules of the keyboard live in `app/hotkeys.rs` and in
//! `app/shortcuts.rs`; this module only wires them to the messages of
//! the window.

use iced::Task;
use phairdj_core::config::keymap::Intent;

use crate::app::{
    hotkeys, keymap, library_selection, mixer_session, phase_zoom, shortcuts, AppState, Message,
};

/// The reference of the shortcuts was opened or closed.
pub fn toggle(state: &mut AppState) -> Task<Message> {
    shortcuts::toggle(state);
    Task::none()
}

/// The search field of the reference changed.
pub fn set_search(state: &mut AppState, text: String) -> Task<Message> {
    shortcuts::set_search(state, text);
    Task::none()
}

/// The search field of the reference was cleared.
pub fn clear_search(state: &mut AppState) -> Task<Message> {
    shortcuts::clear_search(state);
    Task::none()
}

/// An action waits for a new key.
pub fn arm_rebind(state: &mut AppState, intent: Intent) -> Task<Message> {
    shortcuts::arm_rebind(state, intent);
    Task::none()
}

/// The rebinding was cancelled.
pub fn cancel_rebind(state: &mut AppState) -> Task<Message> {
    shortcuts::cancel_rebind(state);
    Task::none()
}

/// The filter of the summary bar of the reference changed.
pub fn set_filter(state: &mut AppState, filter: crate::app::ShortcutsFilter) -> Task<Message> {
    shortcuts::set_filter(state, filter);
    Task::none()
}

/// The two actions of a conflict exchange their keys.
pub fn resolve_conflict_swap(state: &mut AppState) -> Task<Message> {
    shortcuts::resolve_conflict_swap(state);
    Task::none()
}

/// The action that holds the key loses it.
pub fn resolve_conflict_take(state: &mut AppState) -> Task<Message> {
    shortcuts::resolve_conflict_take(state);
    Task::none()
}

/// The conflict was called off.
pub fn cancel_conflict(state: &mut AppState) -> Task<Message> {
    shortcuts::cancel_conflict(state);
    Task::none()
}

/// One action of the reference goes back to the shipped binding.
pub fn revert(state: &mut AppState, intent: Intent) -> Task<Message> {
    shortcuts::revert(state, intent);
    Task::none()
}

/// The bindings of the user were released.
pub fn reset(state: &mut AppState) -> Task<Message> {
    shortcuts::reset(state);
    Task::none()
}

/// A key of the keyboard was pressed.
///
/// The key is answered by the rules of the keyboard: a binding that
/// waits for a new key takes the key first, a text field that has the
/// keyboard keeps it, and the map of the window answers the rest.
///
/// The list of the library stands between the keyboard of the DJ and
/// the map: the arrow keys move the selection of the list and the
/// enter key loads the selected track onto the deck that has the
/// focus.  The keys belong to the list only while no text field has
/// the keyboard of the DJ — the list asks for its keys before the map
/// of the window does (see [`hotkeys::the_key_belongs_to_the_list`]).
pub fn key_pressed(
    state: &mut AppState,
    key: iced::keyboard::Key,
    modifiers: iced::keyboard::Modifiers,
) -> Task<Message> {
    if hotkeys::the_key_belongs_to_the_list(state, &key) {
        if let Some(task) = library_selection::handle_key(state, &key, modifiers) {
            return task;
        }
    }

    match hotkeys::handle_key_press(state, key, modifiers) {
        Some(intent) => crate::app::update(state, Message::Hotkey(intent)),
        None => Task::none(),
    }
}

/// A shortcut of the studio was pressed.
///
/// The shortcut is only a shortcut of the studio: the window forwards
/// it and forgets about it.  The intent of the key map names the
/// message of the studio.
pub fn hotkey(state: &mut AppState, intent: Intent) -> Task<Message> {
    // The reference of the shortcuts is a panel of the window: the
    // window answers this intent itself.
    if intent == Intent::ToggleShortcutsHelp {
        shortcuts::toggle(state);
        return Task::none();
    }

    // The quick library of the studio is a list of the window: the
    // window answers this intent itself as well.
    if let Some(message) = hotkeys::window_message(intent) {
        return crate::app::update(state, message);
    }

    let Some(message) = keymap::intent_message(intent) else {
        return Task::none();
    };

    // The zoom of the phase strip is a setting of the user: a shortcut
    // that zooms the strip is remembered as well.
    let zoom_before = state.dj.phase_zoom_factor();

    // The controls of the mixer are settings of the user as well: a
    // shortcut that splits the cue is remembered.
    let mixer_before = state.dj.mixer_session();
    let mixer_edit = mixer_session::classify_edit(&message);

    let task = crate::dj::update(&mut state.dj, message).map(Message::Dj);
    let saved = Task::batch([
        phase_zoom::persist_changed_zoom(state, zoom_before),
        mixer_session::persist_mixer_edit(state, mixer_before, mixer_edit),
    ]);

    Task::batch([task, saved])
}
