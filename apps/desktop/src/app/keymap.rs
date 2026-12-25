// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/keymap.rs — the keyboard map of the window.
//!
//! The map itself lives in `config/keymap.toml`; this module reads it,
//! resolves a key press to an intent and turns the intent into the
//! message of the studio.
//!
//! Three layers of the map:
//!
//!   1. the shipped map, embedded at compile time — the fallback,
//!   2. the shipped file on the disk, when it was found,
//!   3. the copy of the user in the configuration directory of the
//!      platform — its bindings win over the shipped ones.
//!
//! A binding whose key or intent the build does not know is refused
//! when the file is read: a dead binding never reaches the studio.
//!
//! The map of the window is the live map: a key the DJ rebinds is in
//! force at once, and the copy of the user is written with it, so that
//! the binding survives the next start of the application.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap as core_keymap;
use phairdj_core::config::keymap::{Intent, KeySpec};

use crate::dj::DjMessage;

/// The keyboard map of the window.
#[derive(Debug, Clone)]
pub struct Keymap {
    /// The bindings that are in force.
    ///
    /// The map is shared, so that the panels can hold it without
    /// copying the bindings for every message.
    map: Arc<core_keymap::Keymap>,
    /// The shipped bindings, without the changes of the user.
    ///
    /// The map is the fallback of the reset: the bindings the
    /// application ships with come back when the user releases his
    /// changes.
    shipped: Arc<core_keymap::Keymap>,
}

impl Keymap {
    /// Read the map of the window.
    ///
    /// The shipped file and the copy of the user are read when they
    /// exist; a file that cannot be read is reported as a warning and
    /// the map below it stays in place.  The answer is the map and the
    /// warnings of the load.
    pub fn load(shipped: Option<&Path>, user: Option<&Path>) -> (Keymap, Vec<String>) {
        let mut warnings: Vec<String> = Vec::new();

        let mut base = match core_keymap::Keymap::embedded() {
            Ok(map) => map,
            Err(error) => {
                warnings.push(format!(
                    "The built-in key map could not be read ({error}). The window starts without shortcuts."
                ));
                return (
                    Keymap {
                        map: Arc::new(core_keymap::Keymap::default()),
                        shipped: Arc::new(core_keymap::Keymap::default()),
                    },
                    warnings,
                );
            }
        };

        if let Some(path) = shipped {
            if path.exists() {
                match read_map(path) {
                    Ok(file) => base = file,
                    Err(error) => warnings.push(format!(
                        "The key map {} could not be read ({error}). The built-in map is used.",
                        path.display()
                    )),
                }
            }
        }

        let mut effective = base.clone();
        if let Some(path) = user {
            if path.exists() {
                match read_map(path) {
                    Ok(file) => effective.merge(file),
                    Err(error) => warnings.push(format!(
                        "The key map of the user could not be read ({error}). The shipped bindings are used."
                    )),
                }
            }
        }

        (
            Keymap {
                map: Arc::new(effective),
                shipped: Arc::new(base),
            },
            warnings,
        )
    }

    /// The map of the window, as the core holds it.
    ///
    /// The reference of the shortcuts reads the map through it: it needs
    /// the bindings of every action and the keys of the shipped map, to
    /// tell a change of the user from a shipped binding.
    pub fn core_map(&self) -> &core_keymap::Keymap {
        &self.map
    }

    /// The shipped bindings, without the changes of the user.
    ///
    /// The map is the yardstick of the reference: a line that differs
    /// from it carries a change of the user.
    pub fn shipped_map(&self) -> &core_keymap::Keymap {
        &self.shipped
    }

    /// The action a key press stands for.
    ///
    /// The answer is `None` for a key the map does not bind.
    pub fn resolve(&self, key: Key, modifiers: Modifiers) -> Option<Intent> {
        self.map
            .bindings()
            .iter()
            .find(|binding| matches(&binding.key, &key, modifiers))
            .map(|binding| binding.intent)
    }

    /// Bind a key to an action and write the map of the user.
    ///
    /// The map of the window changes only when the file of the user was
    /// written: the live map and the file never disagree.  The answer
    /// is the key the action had before.
    pub fn rebind_and_save(
        &mut self,
        intent: Intent,
        key: KeySpec,
        path: &Path,
    ) -> Result<Option<KeySpec>, String> {
        let mut map = (*self.map).clone();
        let previous = map.rebind(intent, key);

        core_keymap::Keymap::overrides_of(&self.shipped, &map)
            .save_to(path)
            .map_err(|error| error.to_string())?;

        self.map = Arc::new(map);

        Ok(previous)
    }

    /// Exchange the keys of two actions and write the map of the user.
    ///
    /// The map of the window changes only when the file of the user was
    /// written: the live map and the file never disagree.  The answer
    /// tells which key the two actions carry now.
    pub fn swap_and_save(
        &mut self,
        intent_a: Intent,
        key_for_a: KeySpec,
        intent_b: Intent,
        path: &Path,
    ) -> Result<core_keymap::SwapOutcome, String> {
        let mut map = (*self.map).clone();

        let outcome = map
            .swap_bindings(intent_a, key_for_a, intent_b)
            .ok_or_else(|| "the two actions cannot exchange their keys".to_string())?;

        core_keymap::Keymap::overrides_of(&self.shipped, &map)
            .save_to(path)
            .map_err(|error| error.to_string())?;

        self.map = Arc::new(map);

        Ok(outcome)
    }

    /// Restore the shipped bindings and write the map of the user.
    ///
    /// The file of the user keeps its place, but it no longer holds a
    /// change: the bindings the application ships with are in force
    /// again.
    pub fn reset_and_save(&mut self, path: &Path) -> Result<(), String> {
        core_keymap::Keymap::overrides_of(&self.shipped, &self.shipped)
            .save_to(path)
            .map_err(|error| error.to_string())?;

        self.map = self.shipped.clone();

        Ok(())
    }

    /// Bring one action back to the shipped binding and write the map of
    /// the user.
    ///
    /// The map of the window changes only when the file of the user was
    /// written: the live map and the file never disagree.  The answer
    /// tells what the revert did, so that the window can report the
    /// action that lost a key to the restored one.
    pub fn revert_and_save(
        &mut self,
        intent: Intent,
        path: &Path,
    ) -> Result<core_keymap::RevertOutcome, String> {
        let mut map = (*self.map).clone();
        let outcome = map.revert_intent(&self.shipped, intent);

        core_keymap::Keymap::overrides_of(&self.shipped, &map)
            .save_to(path)
            .map_err(|error| error.to_string())?;

        self.map = Arc::new(map);

        Ok(outcome)
    }
}

/// The path of the key map of the user.
///
/// The file lives next to the settings of the user, in the
/// configuration directory of the platform.
pub fn user_keymap_path(settings_path: &Path) -> PathBuf {
    settings_path
        .parent()
        .map(|directory| directory.join(core_keymap::USER_KEYMAP_FILE_NAME))
        .unwrap_or_else(|| PathBuf::from(core_keymap::USER_KEYMAP_FILE_NAME))
}

/// Read a key map from a file.
fn read_map(path: &Path) -> Result<core_keymap::Keymap, String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    core_keymap::Keymap::parse(&text).map_err(|error| error.to_string())
}

/// The key of a key press, as the map of the window writes it.
///
/// The answer is `None` for a key the window does not know: such a key
/// cannot be bound, because the binding would never fire.
pub fn key_spec_from(key: &Key, modifiers: Modifiers) -> Option<KeySpec> {
    match key {
        Key::Named(named) => {
            let name = named_name(*named)?;
            Some(KeySpec {
                key: name.to_string(),
                control: modifiers.control(),
                shift: modifiers.shift(),
                alt: modifiers.alt(),
                command: modifiers.logo(),
            })
        }
        Key::Character(text) => {
            // The shift of the keyboard is a modifier of the binding
            // and not part of the name of the key: the symbol above the
            // "1" is the "1" with the shift key held.
            let name = normalize_character(text)?;
            Some(KeySpec {
                key: name.to_string(),
                control: modifiers.control(),
                shift: modifiers.shift(),
                alt: modifiers.alt(),
                command: modifiers.logo(),
            })
        }
        Key::Unidentified => None,
    }
}

// ---------------------------------------------------------------------------
// The message of an intent
// ---------------------------------------------------------------------------

/// The message of the studio an intent stands for.
///
/// The answer is `None` for an intent the window answers itself: the
/// reference of the shortcuts and the quick library of the studio are
/// panels of the window and not a move of the studio.  Every other
/// intent of the vocabulary has exactly one message: the match is
/// exhaustive, so an intent without a message cannot be compiled.
pub fn intent_message(intent: Intent) -> Option<DjMessage> {
    let message = match intent {
        Intent::TogglePlay { deck } => DjMessage::TogglePlay { deck: deck.index() },
        Intent::JumpToCue { deck } => DjMessage::JumpToCue { deck: deck.index() },
        Intent::SetCue { deck } => DjMessage::SetCue { deck: deck.index() },
        Intent::Sync { deck } => DjMessage::SyncDeck(deck.index() as usize),
        Intent::ToggleLoop { deck } => DjMessage::ToggleLoop { deck: deck.index() },
        // The loop of four beats is placed at the playhead and taken
        // away again when it already runs in that size: the message of
        // the studio does the work.
        Intent::ToggleLoop4 { deck } => DjMessage::SetLoopBeats {
            deck: deck.index(),
            beats: 4,
        },
        Intent::ToggleSlip { deck } => DjMessage::ToggleSlip { deck: deck.index() },
        Intent::ToggleQuantize { deck } => DjMessage::ToggleQuantize { deck: deck.index() },
        Intent::HotCue { deck, slot } => DjMessage::HotCuePad {
            deck: deck.index(),
            slot,
        },
        Intent::BeatJump { deck, beats } => DjMessage::BeatJump {
            deck: deck.index() as usize,
            beats,
        },
        Intent::VinylBrake { deck } => DjMessage::VinylBrake(deck.index()),
        // The instant double puts the track of the deck onto the other
        // one: the deck of the intent is the deck the track is taken
        // from.
        Intent::CloneDeck { deck } => DjMessage::CloneDeckToOther(deck.index() as usize),
        Intent::TogglePanicMute => DjMessage::TogglePanicMute,
        Intent::ToggleCueSplit => DjMessage::ToggleCueSplit,
        Intent::ResetCrossfader => DjMessage::ResetCrossfader,
        Intent::ToggleFocusedDeck => DjMessage::ToggleFocusedDeck,
        Intent::ZoomPhaseIn => DjMessage::ZoomPhaseWaveformIn,
        Intent::ZoomPhaseOut => DjMessage::ZoomPhaseWaveformOut,
        // The pads of the sampler are counted from zero in the studio.
        Intent::TriggerSamplerPad { pad } => DjMessage::TriggerSample { slot: pad },
        // The window answers the reference of the shortcuts itself.
        Intent::ToggleShortcutsHelp => return None,
        // The quick library of the studio is a list of the window: the
        // window answers this intent itself as well (see
        // `hotkeys::window_message`).
        Intent::ToggleQuickLibraryExpanded => return None,
    };

    Some(message)
}

// ---------------------------------------------------------------------------
// The keys
// ---------------------------------------------------------------------------

/// True when a key press is the key of a binding.
///
/// The modifiers of the binding have to be pressed exactly: a binding
/// on `Ctrl+1` does not fire when the shift key is held as well, so
/// that two bindings never fight for the same key.
fn matches(spec: &KeySpec, key: &Key, modifiers: Modifiers) -> bool {
    if spec.control != modifiers.control()
        || spec.shift != modifiers.shift()
        || spec.alt != modifiers.alt()
        || spec.command != modifiers.logo()
    {
        return false;
    }

    match key {
        Key::Named(named) => named_name(*named)
            .map(|name| name.eq_ignore_ascii_case(spec.key.trim()))
            .unwrap_or(false),
        Key::Character(text) => normalize_character(text) == normalize_character(spec.key.trim()),
        Key::Unidentified => false,
    }
}

/// The name of a named key, as the keymap file writes it.
///
/// The answer is `None` for a key the map may not bind: such a binding
/// would never fire, so the file is refused instead.
fn named_name(named: Named) -> Option<&'static str> {
    Some(match named {
        Named::F1 => "F1",
        Named::F2 => "F2",
        Named::F3 => "F3",
        Named::F4 => "F4",
        Named::F5 => "F5",
        Named::F6 => "F6",
        Named::F7 => "F7",
        Named::F8 => "F8",
        Named::F9 => "F9",
        Named::F10 => "F10",
        Named::F11 => "F11",
        Named::F12 => "F12",
        Named::Escape => "Escape",
        Named::Tab => "Tab",
        Named::Space => "Space",
        Named::Enter => "Enter",
        Named::Backspace => "Backspace",
        Named::Delete => "Delete",
        Named::Insert => "Insert",
        Named::Home => "Home",
        Named::End => "End",
        Named::PageUp => "PageUp",
        Named::PageDown => "PageDown",
        Named::ArrowLeft => "Left",
        Named::ArrowRight => "Right",
        Named::ArrowUp => "Up",
        Named::ArrowDown => "Down",
        _ => return None,
    })
}

/// The key of a binding of the map.
///
/// The answer is `None` when the name of the binding is not a key the
/// window knows: such a binding is dead and the file is refused.
#[cfg(test)]
pub fn key_of(spec: &KeySpec) -> Option<Key> {
    let name = spec.key.trim();

    if name.chars().count() == 1 {
        let character = name.chars().next()?;
        return Some(Key::Character(character.to_string().into()));
    }

    let named = match name.to_ascii_lowercase().as_str() {
        "f1" => Named::F1,
        "f2" => Named::F2,
        "f3" => Named::F3,
        "f4" => Named::F4,
        "f5" => Named::F5,
        "f6" => Named::F6,
        "f7" => Named::F7,
        "f8" => Named::F8,
        "f9" => Named::F9,
        "f10" => Named::F10,
        "f11" => Named::F11,
        "f12" => Named::F12,
        "escape" => Named::Escape,
        "tab" => Named::Tab,
        "space" => Named::Space,
        "enter" => Named::Enter,
        "backspace" => Named::Backspace,
        "delete" => Named::Delete,
        "insert" => Named::Insert,
        "home" => Named::Home,
        "end" => Named::End,
        "pageup" => Named::PageUp,
        "pagedown" => Named::PageDown,
        "left" => Named::ArrowLeft,
        "right" => Named::ArrowRight,
        "up" => Named::ArrowUp,
        "down" => Named::ArrowDown,
        _ => return None,
    };

    Some(Key::Named(named))
}

/// The character of a key, without the shift of the keyboard.
///
/// A digit that is typed with the shift key held arrives as the symbol
/// above it (`!` instead of `1`); the binding names the digit, so the
/// symbol is brought back to the digit it stands for.  The layout is
/// the English one, the layout the shipped map is written for.
fn normalize_character(text: &str) -> Option<char> {
    let character = text.trim().chars().next()?;

    Some(match character {
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        other => other.to_ascii_lowercase(),
    })
}
