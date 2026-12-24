// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/hotkeys.rs — the shortcuts of the studio.
//!
//! The shortcuts are the keys a DJ uses during a set: they work in the
//! dark and they never interfere with typing in the search field,
//! because none of them is a character key.
//!
//! The mapping is a pure function so that the tests can prove which key
//! does what.  The keys that carry text are not mapped: a character key
//! belongs to the search field and is never a shortcut, which keeps
//! typing in the search field free of side effects.
//!
//! The function keys are laid out the way a DJ controller is:
//!
//!   * F1 and F2 start and stop deck A and deck B,
//!   * F3 and F4 move deck A one beat back and one beat forward,
//!   * F5 and F6 send deck A and deck B back to their cue point,
//!   * F7 and F8 move deck B one beat back and one beat forward,
//!   * Tab moves the focus from one deck to the other.
//!
//! Tab carries no text either, so it never steals a character of the
//! search field; it moves the focus of the interface and of the studio
//! at the same time.

use crate::dj::{DjMessage, DECK_A, DECK_B};

/// A key of the studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    /// The transport of deck A was pressed.
    TogglePlayDeckA,
    /// The transport of deck B was pressed.
    TogglePlayDeckB,
    /// Deck A jumped to its cue point.
    JumpToCueDeckA,
    /// Deck B jumped to its cue point.
    JumpToCueDeckB,
    /// The panic mute was engaged or released.
    TogglePanicMute,
    /// Deck A moved one beat back on its beatgrid.
    BeatJumpDeckABack,
    /// Deck A moved one beat forward on its beatgrid.
    BeatJumpDeckAForward,
    /// Deck B moved one beat back on its beatgrid.
    BeatJumpDeckBBack,
    /// Deck B moved one beat forward on its beatgrid.
    BeatJumpDeckBForward,
    /// The focus of the studio moved to the other deck.
    ToggleFocusedDeck,
}

/// The action a key stands for.
///
/// Only the keys that carry no text are mapped: a character key belongs
/// to the search field and is never a shortcut.
pub fn hotkey_for(key: iced::keyboard::Key) -> Option<Hotkey> {
    use iced::keyboard::key::Named;

    match key {
        iced::keyboard::Key::Named(Named::F1) => Some(Hotkey::TogglePlayDeckA),
        iced::keyboard::Key::Named(Named::F2) => Some(Hotkey::TogglePlayDeckB),
        iced::keyboard::Key::Named(Named::F3) => Some(Hotkey::BeatJumpDeckABack),
        iced::keyboard::Key::Named(Named::F4) => Some(Hotkey::BeatJumpDeckAForward),
        iced::keyboard::Key::Named(Named::F5) => Some(Hotkey::JumpToCueDeckA),
        iced::keyboard::Key::Named(Named::F6) => Some(Hotkey::JumpToCueDeckB),
        iced::keyboard::Key::Named(Named::F7) => Some(Hotkey::BeatJumpDeckBBack),
        iced::keyboard::Key::Named(Named::F8) => Some(Hotkey::BeatJumpDeckBForward),
        iced::keyboard::Key::Named(Named::Escape) => Some(Hotkey::TogglePanicMute),
        iced::keyboard::Key::Named(Named::Tab) => Some(Hotkey::ToggleFocusedDeck),
        _ => None,
    }
}

/// The message of a key press.
///
/// The function has the shape the keyboard subscription of `iced`
/// expects: a plain function from the key to the message.
pub fn hotkey_from_key(
    key: iced::keyboard::Key,
    _modifiers: iced::keyboard::Modifiers,
) -> Option<crate::app::Message> {
    hotkey_for(key).map(crate::app::Message::Hotkey)
}

/// The message of the studio a shortcut stands for.
///
/// The function is the way from a key to the studio: the window carries
/// the message on and forgets about the key.
pub fn hotkey_message(hotkey: Hotkey) -> DjMessage {
    match hotkey {
        Hotkey::TogglePlayDeckA => DjMessage::TogglePlay { deck: DECK_A },
        Hotkey::TogglePlayDeckB => DjMessage::TogglePlay { deck: DECK_B },
        Hotkey::JumpToCueDeckA => DjMessage::JumpToCue { deck: DECK_A },
        Hotkey::JumpToCueDeckB => DjMessage::JumpToCue { deck: DECK_B },
        Hotkey::TogglePanicMute => DjMessage::TogglePanicMute,
        Hotkey::BeatJumpDeckABack => DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: -1,
        },
        Hotkey::BeatJumpDeckAForward => DjMessage::BeatJump {
            deck: DECK_A as usize,
            beats: 1,
        },
        Hotkey::BeatJumpDeckBBack => DjMessage::BeatJump {
            deck: DECK_B as usize,
            beats: -1,
        },
        Hotkey::BeatJumpDeckBForward => DjMessage::BeatJump {
            deck: DECK_B as usize,
            beats: 1,
        },
        Hotkey::ToggleFocusedDeck => DjMessage::ToggleFocusedDeck,
    }
}
