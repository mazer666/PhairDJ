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

use iced::keyboard::{Key, Modifiers};

use crate::app::keymap;
use crate::app::Message;

/// The message of a key press.
///
/// The function has the shape the keyboard subscription of `iced`
/// expects: a plain function from the key to the message.
pub fn hotkey_from_key(key: Key, modifiers: Modifiers) -> Option<Message> {
    keymap::current()
        .resolve(key, modifiers)
        .map(Message::Hotkey)
}
