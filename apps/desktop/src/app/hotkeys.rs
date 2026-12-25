// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/hotkeys.rs — the shortcuts of the studio.
//!
//! The bindings themselves live in `config/keymap.toml`; this module
//! only carries a key press into the studio.  A key that the map does
//! not bind does nothing, so the keys that carry text — the ones the
//! search field of the library needs — never trigger an action.
//!
//! The rules of the map are the rules of the file:
//!
//!   * a binding on a character key always carries a modifier, so the
//!     search field keeps every character the DJ types;
//!   * a binding names an intent the build knows, so no binding of the
//!     file is dead.
//!
//! The key press comes into the window as a message and not as an
//! action: the window knows the map that is in force, and it knows
//! whether the keys belong to a text field or to a binding that waits
//! for a new key.  The map of the window is therefore read at the
//! moment of the key press, and a key the DJ has just rebound is in
//! force at once.
//!
//! Three things stand between the key and the studio, and they are
//! checked in this order:
//!
//!   * a binding that waits for a new key takes the key first;
//!   * a question that waits for the decision of the DJ stands in the
//!     way of the studio;
//!   * a text field that has the keyboard keeps it: the keys are the
//!     DJ's and not the studio's, until he leaves the field.
//!
//! The keys of the list of the library stand the other way round: the
//! list of the library asks for them before the map of the window does
//! (see [`the_key_belongs_to_the_list`]).
//!
//! A few actions of the map belong to the window and not to the engine:
//! the quick library of the studio is a list of the window.  Such an
//! intent is answered by the window itself (see [`window_message`]), so
//! that it never travels through the studio.

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::Intent;

use crate::app::Message;

use super::typing;
use super::{library_selection, shortcuts, AppState};

/// The message of a key press.
///
/// The function has the shape the keyboard subscription of `iced`
/// expects: a plain function from the key to the message.  Every key
/// press comes into the window; the window decides what it means.
pub fn key_press_message(key: Key, modifiers: Modifiers) -> Option<Message> {
    Some(Message::KeyPressed(key, modifiers))
}

/// Whether the keyboard belongs to the DJ and not to the studio.
///
/// Three things take the keyboard away from the studio:
///
///   * a binding that waits for a new key;
///   * a question that waits for the decision of the DJ;
///   * a text field that has the keyboard.
///
/// The window asks the question before it hands a key to the list of
/// the library: the arrow keys of the list are the keys of the DJ
/// while he types.
pub fn keyboard_belongs_to_the_dj(state: &AppState) -> bool {
    state.shortcuts_rebind.is_some()
        || state.pending_shortcut_conflict.is_some()
        || typing::active(state)
}

/// Whether the key belongs to the list of the library.
///
/// The keys of the list move the selection of the DJ: the arrow keys
/// walk through the rows, the home key takes the selection to the first
/// row, the end key to the last one and the page keys walk a page at a
/// time.  The enter key loads the selected track onto the deck that
/// has the focus.
///
/// The keys belong to the list only while the keyboard is not the DJ's:
/// a text field that has the keyboard, a binding that waits for a new
/// key or a question that waits for the decision of the DJ takes the
/// key first.
pub fn the_key_belongs_to_the_list(state: &AppState, key: &Key) -> bool {
    !keyboard_belongs_to_the_dj(state) && library_selection::answers_the_list_key(key)
}

/// The message of the window an intent stands for.
///
/// A few actions of the map belong to the window and not to the engine:
/// the quick library of the studio is a list of the window, and the
/// engine knows nothing of it.  Such an intent never travels through
/// the studio; the window answers it itself.
///
/// The answer is `None` for every intent that is a move of the studio:
/// those stand for a message of the engine (see `keymap::intent_message`).
pub fn window_message(intent: Intent) -> Option<Message> {
    match intent {
        Intent::ToggleQuickLibraryExpanded => Some(Message::ToggleQuickLibraryExpanded),
        _ => None,
    }
}

/// Answer a key press.
///
/// The answer is the intent of the studio that the key stands for, or
/// `None` when the key means nothing for the studio.  The window asks
/// the map that is in force at this very moment, so a key the DJ has
/// just rebound is in force at once.
///
/// A key that belongs to a text field never reaches the studio: the
/// keys are the DJ's while he types.  The escape key is the way out of
/// the field — it gives the keyboard back to the studio without
/// silencing the mixer.
pub fn handle_key_press(state: &mut AppState, key: Key, modifiers: Modifiers) -> Option<Intent> {
    // A binding that waits for a new key takes the key first: the key
    // the DJ presses becomes the key of the action.  A key that waits
    // for the decision of the DJ takes it as well: the question stands
    // in the way of the studio.
    if state.shortcuts_rebind.is_some() || state.pending_shortcut_conflict.is_some() {
        shortcuts::capture_rebind(state, key, modifiers);
        return None;
    }

    // The keyboard belongs to a text field of the DJ: the keys are his
    // and not the studio's.  The escape key gives the keyboard back.
    if typing::active(state) {
        if matches!(key, Key::Named(Named::Escape)) {
            typing::end(state);
        }
        return None;
    }

    // The map of the window decides what the key means.
    state.keymap.resolve(key, modifiers)
}
