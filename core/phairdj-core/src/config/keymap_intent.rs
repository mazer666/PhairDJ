// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/keymap_intent.rs — the vocabulary of the actions a key can
//! stand for.
//!
//! The vocabulary lives in the code: the deck an action belongs to and
//! the action itself.  Every action of the studio is named here exactly
//! once, and the string that names it in the file of the key map is
//! read and written here.
//!
//! The map itself — the bindings, the merge of the layers and the file
//! of the user — lives in `config/keymap.rs`.

use crate::types::{HOT_CUE_SLOT_COUNT, SAMPLER_PAD_COUNT};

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
    /// The quick library of the studio was expanded or compacted.
    ///
    /// The intent belongs to the window and not to the engine: the
    /// quick library is the list next to the decks, and the DJ opens
    /// it to browse the crates and the tracks.
    ToggleQuickLibraryExpanded,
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
            ["view", "toggle_quick_library"] => Some(Intent::ToggleQuickLibraryExpanded),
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
            Intent::ToggleQuickLibraryExpanded => String::from("view.toggle_quick_library"),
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
        intents.push(Intent::ToggleQuickLibraryExpanded);
        intents
    }
}
