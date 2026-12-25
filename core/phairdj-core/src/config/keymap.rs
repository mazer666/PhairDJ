// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/keymap.rs — the keyboard map of the studio.
//!
//! `config/keymap.toml` binds keys to intent strings.  The intent
//! vocabulary lives in the code, in `config/keymap_intent.rs`: a file
//! with an intent this build does not know is refused, so a dead
//! binding can never reach the studio (ADR-0008, rule 8).
//!
//! Two layers:
//!
//!   1. `config/keymap.toml` — the shipped map.  It is embedded at
//!      compile time and may also be read from the disk.
//!   2. `<app-support>/PhairDJ/keymap.toml` — the copy of the user.  Its
//!      bindings win over the shipped ones; the rest of the shipped map
//!      stays in place.
//!
//! The copy of the user can also *release* a key: a key in the list
//! `released` loses its shipped binding, so that an action the DJ has
//! moved to another key does not fire twice (see [`Keymap::overrides_of`]).
//!
//! The format of an intent string:
//!
//!   <namespace>.<scope>.<action>[.<argument>]
//!
//! Examples: `deck.A.toggle_play`, `deck.A.hot_cue.3`,
//! `deck.B.beat_jump.-4`, `master.panic_toggle`.
//!
//! The format of a key:
//!
//!   <modifier>+<modifier>+<key>
//!
//! Examples: `F1`, `Ctrl+Shift+1`, `Escape`.  The modifiers are
//! `Ctrl`, `Shift`, `Alt` and `Cmd`; the key is a single character or
//! the name of a key (`F1` … `F12`, `Escape`, `Tab`, `Space`, `Enter`,
//! `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`,
//! `Left`, `Right`, `Up`, `Down`).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::{Error, Result};

pub use super::keymap_intent::{Deck, Intent};

/// The shipped keymap, embedded at compile time.
///
/// The file is the source of truth of the shipped bindings; the copy on
/// the disk is read as well, so that a user can change the map without
/// rebuilding the application.
pub const EMBEDDED_KEYMAP: &str = include_str!("../../../../config/keymap.toml");

/// The name of the file the key map of the user is written to.
///
/// The file lives next to the settings of the user, in the
/// configuration directory of the platform.
pub const USER_KEYMAP_FILE_NAME: &str = "keymap.toml";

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
fn same_key(left: &KeySpec, right: &KeySpec) -> bool {
    left.control == right.control
        && left.shift == right.shift
        && left.alt == right.alt
        && left.command == right.command
        && left.key.trim().eq_ignore_ascii_case(right.key.trim())
}

/// One binding of the keymap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// The key the binding listens to.
    pub key: KeySpec,
    /// The action the key stands for.
    pub intent: Intent,
    /// The intent string as it was written in the file.
    ///
    /// The string is kept so that a message about a broken binding can
    /// name the line the user has to repair.
    pub intent_text: String,
}

/// The outcome of the revert of one action.
///
/// The outcome tells the window what the revert did, so that the DJ
/// learns about the action that lost a key to the restored one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RevertOutcome {
    /// The keys the action carries again.
    pub restored_keys: Vec<KeySpec>,
    /// The actions that lost a key to the restored ones, with the key
    /// they held.
    pub displaced: Vec<(Intent, KeySpec)>,
    /// The keys the custom binding held and that are free again.
    pub freed_keys: Vec<KeySpec>,
}

/// The outcome of a swap of two bindings.
///
/// The outcome tells the window what the swap did, so that the DJ can
/// learn that both actions carry a key again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapOutcome {
    /// The action that took the new key.
    pub intent_a: Intent,
    /// The action that gave its key away.
    pub intent_b: Intent,
    /// The key the first action carries now.
    pub key_for_a: KeySpec,
    /// The key the second action carries now.
    pub key_for_b: KeySpec,
}

/// The keyboard map of the studio.
#[derive(Debug, Clone, Default)]
pub struct Keymap {
    /// The bindings, in the order of the file.
    bindings: Vec<Binding>,
    /// The keys the file releases.
    ///
    /// The shipped binding of a released key is taken away when the two
    /// maps are merged: an action the DJ has moved to another key does
    /// not fire on the old one any more.
    released: Vec<String>,
}

/// The file the keymap is written in.
#[derive(Debug, Deserialize)]
struct KeymapFile {
    /// The bindings of the file.
    #[serde(default)]
    keymap: BTreeMap<String, String>,
    /// The keys the file releases.
    #[serde(default)]
    released: Vec<String>,
}

impl Keymap {
    /// Read a keymap from a TOML document.
    ///
    /// A binding with an intent this build does not know is an error:
    /// the map is refused instead of carrying a binding that does
    /// nothing.
    pub fn parse(text: &str) -> Result<Keymap> {
        let file: KeymapFile = toml::from_str(text)?;
        let mut bindings = Vec::new();

        for (key_text, intent_text) in &file.keymap {
            let key = KeySpec::parse(key_text)?;
            let intent = Intent::parse(intent_text).ok_or_else(|| {
                Error::Settings(format!(
                    "the key '{key_text}' names the unknown intent '{intent_text}'"
                ))
            })?;
            bindings.push(Binding {
                key,
                intent,
                intent_text: intent_text.clone(),
            });
        }

        Ok(Keymap {
            bindings,
            released: file.released,
        })
    }

    /// The keymap that is shipped with the application.
    pub fn embedded() -> Result<Keymap> {
        Keymap::parse(EMBEDDED_KEYMAP)
    }

    /// The bindings of the map.
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// The keys the map releases.
    pub fn released(&self) -> &[String] {
        &self.released
    }

    /// The action a key stands for.
    pub fn intent_for(&self, key: &KeySpec) -> Option<Intent> {
        self.bindings
            .iter()
            .find(|binding| &binding.key == key)
            .map(|binding| binding.intent)
    }

    /// The intents of the map, without duplicates.
    pub fn intents(&self) -> Vec<Intent> {
        let mut intents: Vec<Intent> = Vec::new();
        for binding in &self.bindings {
            if !intents.contains(&binding.intent) {
                intents.push(binding.intent);
            }
        }
        intents
    }

    /// The keys the map binds an action to.
    ///
    /// The list holds every key the action answers to; an action without
    /// a binding of its own has an empty list.
    pub fn keys_of(&self, intent: Intent) -> Vec<KeySpec> {
        self.bindings
            .iter()
            .filter(|binding| binding.intent == intent)
            .map(|binding| binding.key.clone())
            .collect()
    }

    /// The action a key stands for in the map.
    ///
    /// The answer is `None` for a key the map does not bind.
    pub fn action_of_key(&self, key: &KeySpec) -> Option<Intent> {
        self.bindings
            .iter()
            .find(|binding| same_key(&binding.key, key))
            .map(|binding| binding.intent)
    }

    /// True when the map binds an action to a key the shipped map does
    /// not bind it to.
    ///
    /// The answer is the question the reference of the shortcuts asks:
    /// does this line carry a change of the user?  An action the shipped
    /// map binds and the map in force does not bind is a change as well:
    /// the action lost its key.
    pub fn is_customized(&self, shipped: &Keymap, intent: Intent) -> bool {
        let current = self.keys_of(intent);
        let original = shipped.keys_of(intent);

        if original.is_empty() {
            return !current.is_empty();
        }

        current.len() != original.len()
            || !current
                .iter()
                .all(|key| original.iter().any(|other| same_key(other, key)))
    }

    /// Take the bindings of another map over.
    ///
    /// A binding of the same key is replaced by the new one; a binding
    /// of a key the other map does not mention is added.  The user copy
    /// of the keymap therefore overrides the shipped map key by key and
    /// leaves the rest of it in place.
    ///
    /// A key the other map releases loses its binding: the action it
    /// stood for was moved to another key.
    pub fn merge(&mut self, other: Keymap) {
        for released in &other.released {
            let key = match KeySpec::parse(released) {
                Ok(key) => key,
                // A key the map cannot read is left alone: the file was
                // read already and the warning belongs to the reader.
                Err(_) => continue,
            };
            self.bindings
                .retain(|binding| !same_key(&binding.key, &key));
        }

        for binding in other.bindings {
            match self
                .bindings
                .iter_mut()
                .find(|existing| same_key(&existing.key, &binding.key))
            {
                Some(existing) => *existing = binding,
                None => self.bindings.push(binding),
            }
        }
    }

    /// Bind a key to an action.
    ///
    /// The key the action had before is released, and the key it gets
    /// is taken away from the action that held it: two actions never
    /// fight for one key.  The answer is the key the action had before.
    pub fn rebind(&mut self, intent: Intent, key: KeySpec) -> Option<KeySpec> {
        let previous = self
            .bindings
            .iter()
            .find(|binding| binding.intent == intent)
            .map(|binding| binding.key.clone());

        // The action loses the key it had, and the key it gets is
        // taken away from the action that held it.
        self.bindings
            .retain(|binding| binding.intent != intent && !same_key(&binding.key, &key));

        self.bindings.push(Binding {
            key,
            intent,
            intent_text: intent.as_string(),
        });

        previous
    }

    /// Exchange the keys of two actions.
    ///
    /// The first action takes the key the second one holds, and the
    /// second one takes the key the first one had: neither of the two
    /// actions is left without a key.  The answer tells which key the
    /// two actions carry now.
    ///
    /// The exchange is refused when the second action does not hold the
    /// key, or when the first action has no key to give away: an
    /// exchange that would leave an action without a key is not an
    /// exchange.
    ///
    /// Only the two bindings that stand in the way of each other change:
    /// the other keys of the two actions stay where they are.
    pub fn swap_bindings(
        &mut self,
        intent_a: Intent,
        key_for_a: KeySpec,
        intent_b: Intent,
    ) -> Option<SwapOutcome> {
        if intent_a == intent_b {
            return None;
        }

        // The second action must hold the key that is to be exchanged.
        let holds_key = self
            .bindings
            .iter()
            .any(|binding| binding.intent == intent_b && same_key(&binding.key, &key_for_a));

        if !holds_key {
            return None;
        }

        // The first action must have a key to give away.
        let key_for_b = self
            .bindings
            .iter()
            .find(|binding| binding.intent == intent_a)
            .map(|binding| binding.key.clone())?;

        if same_key(&key_for_b, &key_for_a) {
            return None;
        }

        // The two bindings change their key: the first action takes the
        // key of the second one, and the second one takes the key of
        // the first one.
        for binding in self.bindings.iter_mut() {
            if binding.intent == intent_a && same_key(&binding.key, &key_for_b) {
                binding.key = key_for_a.clone();
            } else if binding.intent == intent_b && same_key(&binding.key, &key_for_a) {
                binding.key = key_for_b.clone();
            }
        }

        Some(SwapOutcome {
            intent_a,
            intent_b,
            key_for_a,
            key_for_b,
        })
    }

    /// Bring one action back to the binding the application ships with.
    ///
    /// The custom binding of the action is released and the shipped
    /// binding comes back.  A shipped key that another action holds is
    /// taken away from it — the way a rebinding takes a key away — and
    /// the action that held it is reported in the answer: it has no key
    /// any more.
    ///
    /// The other actions keep their own bindings: the revert touches the
    /// one action and nothing else.  A key the custom binding held and
    /// that the shipped map binds to another action is released, so that
    /// the file of the user does not carry a binding that does nothing.
    pub fn revert_intent(&mut self, shipped: &Keymap, intent: Intent) -> RevertOutcome {
        let original = shipped.keys_of(intent);
        let mut outcome = RevertOutcome::default();

        // The custom binding of the action goes: only the shipped keys
        // may stay.
        let custom: Vec<KeySpec> = self
            .keys_of(intent)
            .into_iter()
            .filter(|key| !original.iter().any(|other| same_key(other, key)))
            .collect();

        for key in custom {
            self.bindings
                .retain(|binding| !(binding.intent == intent && same_key(&binding.key, &key)));
            outcome.freed_keys.push(key.clone());

            // The key carried a shipped binding of another action: it
            // stays released, so that the other action does not fire on
            // it any more.
            if shipped.action_of_key(&key).is_some() && !self.releases(&key) {
                self.released.push(key.as_string());
            }
        }

        // The shipped keys come back.
        for key in &original {
            let already_bound = self
                .bindings
                .iter()
                .any(|binding| binding.intent == intent && same_key(&binding.key, key));

            if already_bound {
                continue;
            }

            // The key belongs to another action: it is taken away from
            // it, and the action that held it is reported.
            let holder = self
                .bindings
                .iter()
                .find(|binding| same_key(&binding.key, key))
                .cloned();

            if let Some(holder) = holder {
                self.bindings.retain(|binding| !same_key(&binding.key, key));
                outcome.displaced.push((holder.intent, holder.key));
            }

            self.bindings.push(Binding {
                key: key.clone(),
                intent,
                intent_text: intent.as_string(),
            });
            outcome.restored_keys.push(key.clone());
        }

        // The action is bound again: its keys are not released any more.
        self.released.retain(|released| {
            KeySpec::parse(released)
                .map(|key| !original.iter().any(|other| same_key(other, &key)))
                .unwrap_or(true)
        });

        outcome
    }

    /// True when the map releases a key.
    fn releases(&self, key: &KeySpec) -> bool {
        self.released.iter().any(|released| {
            KeySpec::parse(released)
                .map(|other| same_key(&other, key))
                .unwrap_or(false)
        })
    }

    /// The overrides of the user to the shipped map.
    ///
    /// The answer holds the bindings that differ from the shipped map
    /// and the keys of the shipped map that the user released.  Writing
    /// the answer into the file of the user replaces the shipped map
    /// key by key and reproduces the map that is in force.
    pub fn overrides_of(shipped: &Keymap, effective: &Keymap) -> Keymap {
        let mut bindings = Vec::new();

        for binding in &effective.bindings {
            let differs = match shipped
                .bindings
                .iter()
                .find(|other| same_key(&other.key, &binding.key))
            {
                Some(other) => other.intent != binding.intent,
                None => true,
            };

            if differs {
                bindings.push(binding.clone());
            }
        }

        let mut released = Vec::new();
        for binding in &shipped.bindings {
            // A key that the map binds any more is released; a key that
            // carries another action is an override, not a release.
            let still_bound = effective
                .bindings
                .iter()
                .any(|other| same_key(&other.key, &binding.key));

            if !still_bound {
                released.push(binding.key.as_string());
            }
        }

        Keymap { bindings, released }
    }

    /// The map as the file of the user writes it.
    ///
    /// The document holds the bindings of the map and the keys the map
    /// releases; reading it back gives the same map.
    pub fn to_toml(&self) -> String {
        let mut text = String::from(
            "# PhairDJ — the keyboard map of the user.\n\
             #\n\
             # The bindings of this file win over the shipped ones, key by\n\
             # key.  A key in the list `released` has lost its shipped\n\
             # binding.\n\
             #\n\
             # The file belongs to the user: PhairDJ writes it when a key is\n\
             # rebound and reads it when the application starts.\n",
        );

        if !self.released.is_empty() {
            text.push_str("\nreleased = [");
            for (number, released) in self.released.iter().enumerate() {
                if number > 0 {
                    text.push_str(", ");
                }
                text.push_str(&format!("\"{}\"", escape(released)));
            }
            text.push_str("]\n");
        }

        text.push_str("\n[keymap]\n");

        let mut sorted: Vec<&Binding> = self.bindings.iter().collect();
        sorted.sort_by_key(|binding| binding.key.as_string());

        for binding in sorted {
            text.push_str(&format!(
                "\"{}\" = \"{}\"\n",
                escape(&binding.key.as_string()),
                escape(&binding.intent_text)
            ));
        }

        text
    }

    /// Write the map into a file.
    ///
    /// The file is written as a whole and replaces the old one in one
    /// step, with the permissions of a private file: a half written map
    /// can never be read (SEC-004, criterion 3).
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            crate::config::diagnostics::ensure_private_dir(parent)?;
        }

        // A symbolic link in the place of the map would change a file
        // the application does not own.
        crate::config::diagnostics::refuse_symbolic_link(path)?;

        let text = self.to_toml();
        let temporary = path.with_extension("toml.tmp");
        crate::config::write_private_file(&temporary, &text)?;
        std::fs::rename(&temporary, path)?;

        Ok(())
    }
}

/// Escape a text for a TOML string.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}
