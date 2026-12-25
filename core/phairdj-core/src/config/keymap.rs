// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/keymap.rs — the keyboard map of the studio.
//!
//! `config/keymap.toml` binds keys to intent strings.  The intent
//! vocabulary lives here, in the code: a file with an intent this build
//! does not know is refused, so a dead binding can never reach the
//! studio (ADR-0008, rule 8).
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

use crate::types::{HOT_CUE_SLOT_COUNT, SAMPLER_PAD_COUNT};
use crate::{Error, Result};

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

/// The deck an intent belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deck {
    /// Deck A — the left-hand side of the studio.
    A,
    /// Deck B — the right-hand side of the studio.
    B,
}

impl Deck {
    /// The place of the deck in the studio.
    ///
    /// The numbers are the ones of [`crate::types::DECK_A`] and
    /// [`crate::types::DECK_B`], so that every crate names a deck the
    /// same way.
    pub fn index(self) -> u32 {
        match self {
            Deck::A => crate::types::DECK_A,
            Deck::B => crate::types::DECK_B,
        }
    }

    /// The letter the intent strings use for the deck.
    pub fn letter(self) -> char {
        match self {
            Deck::A => 'A',
            Deck::B => 'B',
        }
    }

    /// The deck of a letter of an intent string.
    pub fn from_letter(letter: &str) -> Option<Deck> {
        match letter.trim().to_ascii_uppercase().as_str() {
            "A" => Some(Deck::A),
            "B" => Some(Deck::B),
            _ => None,
        }
    }
}

/// An action of the studio that a key can stand for.
///
/// The variants are the whole vocabulary of the keymap: every action
/// the studio can be asked for by a key is named here exactly once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// The transport of a deck was pressed.
    TogglePlay {
        /// The deck.
        deck: Deck,
    },
    /// A deck jumped to its cue point.
    JumpToCue {
        /// The deck.
        deck: Deck,
    },
    /// The cue point of a deck was stored at the playhead.
    SetCue {
        /// The deck.
        deck: Deck,
    },
    /// A deck was synchronised to the other deck.
    Sync {
        /// The deck.
        deck: Deck,
    },
    /// The auto loop of a deck was switched on or off.
    ToggleLoop {
        /// The deck.
        deck: Deck,
    },
    /// The auto loop of four beats of a deck was switched on or off.
    ///
    /// The loop of four beats is the size the DJ plays most; the
    /// shortcut places it at the playhead and takes it away again when
    /// it already runs in that size.
    ToggleLoop4 {
        /// The deck.
        deck: Deck,
    },
    /// The slip mode of a deck was switched on or off.
    ToggleSlip {
        /// The deck.
        deck: Deck,
    },
    /// The quantize mode of a deck was switched on or off.
    ToggleQuantize {
        /// The deck.
        deck: Deck,
    },
    /// A hot cue pad of a deck was pressed.
    HotCue {
        /// The deck.
        deck: Deck,
        /// The pad: 0 … 7.
        slot: u32,
    },
    /// A deck jumped by a number of beats on its beatgrid.
    BeatJump {
        /// The deck.
        deck: Deck,
        /// The number of beats, negative for backwards.
        beats: i32,
    },
    /// The vinyl brake of a deck was released.
    ///
    /// The brake brings a deck to a stop and pauses it; the length of
    /// the ramp is a setting of the product.
    VinylBrake {
        /// The deck.
        deck: Deck,
    },
    /// The track of a deck was put onto the other deck (the instant
    /// double).
    ///
    /// The clone carries the file, the tempo, the key lock and the place
    /// in the track.  The other deck must be stopped: a deck that plays
    /// is replaced only after the user confirmed it.
    CloneDeck {
        /// The deck the track is taken from.
        deck: Deck,
    },
    /// The panic mute was engaged or released.
    TogglePanicMute,
    /// The cue bus was split or released.
    ///
    /// Split: the left channel of the headphones carries the cue bus and
    /// the right channel carries the master bus, so that the DJ hears the
    /// cued deck and the room at the same time.  Released: both channels
    /// carry the normal blend of the cue signal and the master signal.
    ToggleCueSplit,
    /// The crossfader was put back to the centre.
    ResetCrossfader,
    /// The focus of the studio moved to the other deck.
    ToggleFocusedDeck,
    /// The phase waveform strip was zoomed in.
    ZoomPhaseIn,
    /// The phase waveform strip was zoomed out.
    ZoomPhaseOut,
    /// A pad of the performance sampler was triggered.
    ///
    /// The pad is counted from one in the intent string, the way the
    /// DJ sees it on the sampler of the studio.
    TriggerSamplerPad {
        /// The pad: 0 … 3.
        pad: u8,
    },
    /// The reference of the keyboard shortcuts was opened or closed.
    ///
    /// The intent belongs to the window and not to the studio: the
    /// window shows the reference of the shortcuts it read, so that a
    /// DJ can look the keys up while he plays.
    ToggleShortcutsHelp,
}

impl Intent {
    /// Read an intent from its string.
    ///
    /// The answer is `None` for a string this build does not know: the
    /// caller reports it and refuses the file, so that a binding which
    /// does nothing can never be shipped.
    pub fn parse(text: &str) -> Option<Intent> {
        let parts: Vec<&str> = text.trim().split('.').map(str::trim).collect();

        match parts.as_slice() {
            ["deck", deck, action] => {
                let deck = Deck::from_letter(deck)?;
                match *action {
                    "toggle_play" => Some(Intent::TogglePlay { deck }),
                    "jump_to_cue" => Some(Intent::JumpToCue { deck }),
                    "set_cue" => Some(Intent::SetCue { deck }),
                    "sync" => Some(Intent::Sync { deck }),
                    "loop_toggle" => Some(Intent::ToggleLoop { deck }),
                    "loop_4" => Some(Intent::ToggleLoop4 { deck }),
                    "slip_toggle" => Some(Intent::ToggleSlip { deck }),
                    "quantize_toggle" => Some(Intent::ToggleQuantize { deck }),
                    "vinyl_brake" => Some(Intent::VinylBrake { deck }),
                    "instant_double" => Some(Intent::CloneDeck { deck }),
                    _ => None,
                }
            }
            ["deck", deck, "hot_cue", number] => {
                let deck = Deck::from_letter(deck)?;
                // The pads are counted from one in the intent string, the
                // way the user sees them on the deck.
                let number: u32 = number.parse().ok()?;
                if number == 0 || number as usize > HOT_CUE_SLOT_COUNT {
                    return None;
                }
                Some(Intent::HotCue {
                    deck,
                    slot: number - 1,
                })
            }
            ["deck", deck, "beat_jump", beats] => {
                let deck = Deck::from_letter(deck)?;
                let beats: i32 = beats.parse().ok()?;
                // The beat jump of the transport knows four steps.
                if !matches!(beats, -4 | -1 | 1 | 4) {
                    return None;
                }
                Some(Intent::BeatJump { deck, beats })
            }
            ["master", "panic_toggle"] => Some(Intent::TogglePanicMute),
            ["mixer", "toggle_cue_split"] => Some(Intent::ToggleCueSplit),
            ["mixer", "crossfader", "center"] => Some(Intent::ResetCrossfader),
            ["view", "focus_deck_toggle"] => Some(Intent::ToggleFocusedDeck),
            ["view", "zoom_phase_in"] => Some(Intent::ZoomPhaseIn),
            ["view", "zoom_phase_out"] => Some(Intent::ZoomPhaseOut),
            ["view", "toggle_shortcuts"] => Some(Intent::ToggleShortcutsHelp),
            ["sampler", "pad", number] => {
                // The pads are counted from one in the intent string, the
                // way the DJ sees them on the sampler.
                let number: u8 = number.parse().ok()?;
                if number == 0 || number as usize > SAMPLER_PAD_COUNT {
                    return None;
                }
                Some(Intent::TriggerSamplerPad { pad: number - 1 })
            }
            _ => None,
        }
    }

    /// The intent string of the action.
    ///
    /// The string is the one the keymap file uses; reading an intent
    /// and writing it back gives the same string.
    pub fn as_string(&self) -> String {
        match self {
            Intent::TogglePlay { deck } => format!("deck.{}.toggle_play", deck.letter()),
            Intent::JumpToCue { deck } => format!("deck.{}.jump_to_cue", deck.letter()),
            Intent::SetCue { deck } => format!("deck.{}.set_cue", deck.letter()),
            Intent::Sync { deck } => format!("deck.{}.sync", deck.letter()),
            Intent::ToggleLoop { deck } => format!("deck.{}.loop_toggle", deck.letter()),
            Intent::ToggleLoop4 { deck } => format!("deck.{}.loop_4", deck.letter()),
            Intent::ToggleSlip { deck } => format!("deck.{}.slip_toggle", deck.letter()),
            Intent::ToggleQuantize { deck } => format!("deck.{}.quantize_toggle", deck.letter()),
            Intent::HotCue { deck, slot } => {
                format!("deck.{}.hot_cue.{}", deck.letter(), slot + 1)
            }
            Intent::BeatJump { deck, beats } => {
                format!("deck.{}.beat_jump.{}", deck.letter(), beats)
            }
            Intent::VinylBrake { deck } => format!("deck.{}.vinyl_brake", deck.letter()),
            Intent::CloneDeck { deck } => format!("deck.{}.instant_double", deck.letter()),
            Intent::TogglePanicMute => String::from("master.panic_toggle"),
            Intent::ToggleCueSplit => String::from("mixer.toggle_cue_split"),
            Intent::ResetCrossfader => String::from("mixer.crossfader.center"),
            Intent::ToggleFocusedDeck => String::from("view.focus_deck_toggle"),
            Intent::ZoomPhaseIn => String::from("view.zoom_phase_in"),
            Intent::ZoomPhaseOut => String::from("view.zoom_phase_out"),
            Intent::TriggerSamplerPad { pad } => format!("sampler.pad.{}", pad + 1),
            Intent::ToggleShortcutsHelp => String::from("view.toggle_shortcuts"),
        }
    }

    /// Every action of the vocabulary.
    ///
    /// The list is the answer to the question "which actions exist?";
    /// the test of the keymap uses it to prove that no action is left
    /// without a binding.
    pub fn all() -> Vec<Intent> {
        let mut intents = Vec::new();
        for deck in [Deck::A, Deck::B] {
            intents.push(Intent::TogglePlay { deck });
            intents.push(Intent::JumpToCue { deck });
            intents.push(Intent::SetCue { deck });
            intents.push(Intent::Sync { deck });
            intents.push(Intent::ToggleLoop { deck });
            intents.push(Intent::ToggleLoop4 { deck });
            intents.push(Intent::ToggleSlip { deck });
            intents.push(Intent::ToggleQuantize { deck });
            intents.push(Intent::VinylBrake { deck });
            intents.push(Intent::CloneDeck { deck });
            for slot in 0..HOT_CUE_SLOT_COUNT as u32 {
                intents.push(Intent::HotCue { deck, slot });
            }
            for beats in [-4, -1, 1, 4] {
                intents.push(Intent::BeatJump { deck, beats });
            }
        }
        intents.push(Intent::TogglePanicMute);
        intents.push(Intent::ToggleCueSplit);
        intents.push(Intent::ResetCrossfader);
        intents.push(Intent::ToggleFocusedDeck);
        intents.push(Intent::ZoomPhaseIn);
        intents.push(Intent::ZoomPhaseOut);
        for pad in 0..SAMPLER_PAD_COUNT as u8 {
            intents.push(Intent::TriggerSamplerPad { pad });
        }
        intents.push(Intent::ToggleShortcutsHelp);
        intents
    }
}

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
