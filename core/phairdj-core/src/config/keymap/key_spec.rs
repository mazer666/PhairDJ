// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/keymap/key_spec.rs — the key of the keyboard.
//!
//! A key is a name and a set of modifiers.  The keymap file writes it
//! as `Ctrl+Shift+1`; the window receives it as the name of a key and
//! the modifiers that were held down while it was pressed.

use crate::{Error, Result};

/// The keys the window knows by name.
///
/// A binding on a key outside this list would never fire, so the map
/// of the user refuses such a key.
pub const NAMED_KEYS: [&str; 27] = [
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Escape",
    "Tab",
    "Space",
    "Enter",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Left",
    "Right",
    "Up",
    "Down",
];

/// A key with its modifiers, as the keymap file writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySpec {
    /// The name of the key: `F1`, `Escape`, `Left` or a single character.
    pub key: String,
    /// The control key is held down.
    pub control: bool,
    /// The shift key is held down.
    pub shift: bool,
    /// The alt (option) key is held down.
    pub alt: bool,
    /// The command (super) key is held down.
    pub command: bool,
}

impl KeySpec {
    /// Read a key from its string.
    ///
    /// The answer is an error for a string that names no key or a
    /// modifier this build does not know.
    pub fn parse(text: &str) -> Result<KeySpec> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Settings(String::from(
                "a key of the keymap must not be empty",
            )));
        }

        let mut parts = text.split('+');
        let key = parts.next_back().unwrap_or_default().trim().to_string();
        if key.is_empty() {
            return Err(Error::Settings(format!("the key '{text}' names no key")));
        }

        let mut spec = KeySpec {
            key,
            control: false,
            shift: false,
            alt: false,
            command: false,
        };

        for modifier in parts {
            match modifier.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => spec.control = true,
                "shift" => spec.shift = true,
                "alt" | "option" => spec.alt = true,
                "cmd" | "command" | "meta" | "super" => spec.command = true,
                other => {
                    return Err(Error::Settings(format!(
                        "the key '{text}' names the unknown modifier '{other}'"
                    )))
                }
            }
        }

        Ok(spec)
    }

    /// The spec of a key without any modifier.
    pub fn plain(key: &str) -> KeySpec {
        KeySpec {
            key: key.to_string(),
            control: false,
            shift: false,
            alt: false,
            command: false,
        }
    }

    /// The key as the file of the map writes it.
    ///
    /// The modifiers come first and the key behind them: `Ctrl+Shift+1`.
    /// A letter is written in upper case, the way the key of the
    /// keyboard carries it.
    pub fn as_string(&self) -> String {
        let mut parts: Vec<String> = Vec::new();

        if self.control {
            parts.push(String::from("Ctrl"));
        }
        if self.alt {
            parts.push(String::from("Alt"));
        }
        if self.shift {
            parts.push(String::from("Shift"));
        }
        if self.command {
            parts.push(String::from("Cmd"));
        }
        parts.push(Self::key_label(&self.key));

        parts.join("+")
    }

    /// True when the key is a key that carries text.
    ///
    /// A single character belongs to the search fields of the window:
    /// the DJ types it there, so a binding on it would fire while he
    /// writes.
    pub fn is_character(&self) -> bool {
        self.key.trim().chars().count() == 1
    }

    /// True when the key may carry a binding.
    ///
    /// A key that carries text needs a modifier, and not only the shift
    /// key: the DJ holds the shift key while he writes a capital
    /// letter.  A key by name has to be a key the window knows, so
    /// that a binding never sits on a key that cannot be pressed.
    pub fn may_bind(&self) -> bool {
        if self.is_character() {
            self.control || self.alt || self.command
        } else {
            NAMED_KEYS
                .iter()
                .any(|name| name.eq_ignore_ascii_case(self.key.trim()))
        }
    }

    /// The name of the key, as the file of the map writes it.
    fn key_label(key: &str) -> String {
        let trimmed = key.trim();
        let mut characters = trimmed.chars();

        match (characters.next(), characters.next()) {
            (Some(letter), None) if letter.is_ascii_alphabetic() => {
                letter.to_ascii_uppercase().to_string()
            }
            _ => trimmed.to_string(),
        }
    }
}

/// True when two keys are the same key.
///
/// The name of the key is compared without regard to its case, so that
/// the key `Q` of the file and the key `q` of the keyboard are one key.
pub(super) fn same_key(left: &KeySpec, right: &KeySpec) -> bool {
    left.control == right.control
        && left.shift == right.shift
        && left.alt == right.alt
        && left.command == right.command
        && left.key.trim().eq_ignore_ascii_case(right.key.trim())
}
