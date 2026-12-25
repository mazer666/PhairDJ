// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the keyboard map of the window.
//!
//! The map is read from `config/keymap.toml`; the tests prove that
//! every binding of the shipped map names an action the studio can
//! carry out, and that a key press finds the binding it belongs to.

use iced::keyboard::{key::Named, Key, Modifiers};
use phairdj_core::config::keymap::{Deck, Intent};

use super::keymap::{intent_message, key_of, Keymap};
use crate::dj::DjMessage;

/// The shipped map, without any file of the user.
fn shipped_map() -> Keymap {
    let (keymap, warnings) = Keymap::load(None, None);
    assert!(
        warnings.is_empty(),
        "the shipped map must load without a warning: {warnings:?}"
    );
    keymap
}

#[test]
fn every_binding_of_the_shipped_map_names_a_key_the_window_knows() {
    let keymap = shipped_map();

    for binding in keymap.core_map().bindings() {
        assert!(
            key_of(&binding.key).is_some(),
            "the binding '{}' names a key the window does not know",
            binding.key.key
        );
    }
}

#[test]
fn every_binding_of_the_shipped_map_names_an_action() {
    let keymap = shipped_map();

    assert!(
        !keymap.core_map().bindings().is_empty(),
        "the map must not be empty"
    );

    for binding in keymap.core_map().bindings() {
        assert!(
            Intent::parse(&binding.intent_text).is_some(),
            "the intent '{}' is unknown to the build",
            binding.intent_text
        );
    }
}

#[test]
fn the_shipped_map_binds_every_action_of_the_vocabulary() {
    let keymap = shipped_map();
    let intents = keymap
        .core_map()
        .bindings()
        .iter()
        .map(|binding| binding.intent)
        .collect::<Vec<_>>();

    for intent in Intent::all() {
        assert!(
            intents.contains(&intent),
            "the action '{}' has no binding",
            intent.as_string()
        );
    }
}

#[test]
fn a_key_press_finds_the_binding_of_the_key() {
    let keymap = shipped_map();

    assert_eq!(
        keymap.resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(Intent::TogglePlay { deck: Deck::A })
    );
    assert_eq!(
        keymap.resolve(Key::Named(Named::F2), Modifiers::default()),
        Some(Intent::TogglePlay { deck: Deck::B })
    );
    assert_eq!(
        keymap.resolve(Key::Named(Named::Escape), Modifiers::default()),
        Some(Intent::TogglePanicMute)
    );
    assert_eq!(
        keymap.resolve(Key::Named(Named::Tab), Modifiers::default()),
        Some(Intent::ToggleFocusedDeck)
    );
}

#[test]
fn the_vinyl_brake_is_bound_for_both_decks() {
    let keymap = shipped_map();
    let control_and_alt = Modifiers::CTRL.union(Modifiers::ALT);

    assert_eq!(
        keymap.resolve(Key::Character("a".into()), control_and_alt),
        Some(Intent::VinylBrake { deck: Deck::A })
    );
    assert_eq!(
        keymap.resolve(Key::Character("b".into()), control_and_alt),
        Some(Intent::VinylBrake { deck: Deck::B })
    );
}

#[test]
fn the_instant_double_is_bound_to_a_key_of_both_decks() {
    let keymap = shipped_map();
    let control_and_shift = Modifiers::CTRL.union(Modifiers::SHIFT);

    assert_eq!(
        keymap.resolve(Key::Character("a".into()), control_and_shift),
        Some(Intent::CloneDeck { deck: Deck::A })
    );
    assert_eq!(
        keymap.resolve(Key::Character("b".into()), control_and_shift),
        Some(Intent::CloneDeck { deck: Deck::B })
    );
    assert!(
        matches!(
            intent_message(Intent::CloneDeck { deck: Deck::A }),
            Some(DjMessage::CloneDeckToOther(0))
        ),
        "the instant double must reach the studio"
    );
    assert!(
        matches!(
            intent_message(Intent::CloneDeck { deck: Deck::B }),
            Some(DjMessage::CloneDeckToOther(1))
        ),
        "the instant double must reach the studio"
    );
}

#[test]
fn the_zoom_of_the_phase_strip_is_bound_to_the_plus_and_the_minus_key() {
    let keymap = shipped_map();
    let control = Modifiers::CTRL;

    assert_eq!(
        keymap.resolve(Key::Character("=".into()), control),
        Some(Intent::ZoomPhaseIn)
    );
    assert_eq!(
        keymap.resolve(Key::Character("-".into()), control),
        Some(Intent::ZoomPhaseOut)
    );
}

#[test]
fn the_split_cue_is_bound_to_a_key_of_the_mixer() {
    let keymap = shipped_map();
    let control_and_shift = Modifiers::CTRL.union(Modifiers::SHIFT);

    assert_eq!(
        keymap.resolve(Key::Character("m".into()), control_and_shift),
        Some(Intent::ToggleCueSplit)
    );
    assert!(
        matches!(
            intent_message(Intent::ToggleCueSplit),
            Some(DjMessage::ToggleCueSplit)
        ),
        "the split cue must reach the studio"
    );
}

#[test]
fn a_character_key_without_a_modifier_is_not_bound() {
    let keymap = shipped_map();

    // The search field of the library needs every character key, so no
    // binding may sit on one without a modifier.
    for binding in keymap.core_map().bindings() {
        let is_character = binding.key.key.trim().chars().count() == 1;
        assert!(
            !is_character || binding.key.control || binding.key.command,
            "the binding '{}' sits on a character key without a modifier",
            binding.key.key
        );
    }

    assert_eq!(
        keymap.resolve(Key::Character("q".into()), Modifiers::default()),
        None,
        "a character key must not trigger an action of the studio"
    );
}

#[test]
fn the_modifiers_of_a_binding_have_to_match_exactly() {
    let keymap = shipped_map();

    let control = Modifiers::CTRL;
    let control_and_shift = Modifiers::CTRL.union(Modifiers::SHIFT);

    assert_eq!(
        keymap.resolve(Key::Character("1".into()), control),
        Some(Intent::HotCue {
            deck: Deck::B,
            slot: 0
        })
    );
    assert_eq!(
        keymap.resolve(Key::Character("!".into()), control_and_shift),
        Some(Intent::HotCue {
            deck: Deck::A,
            slot: 0
        })
    );
}

#[test]
fn every_action_carries_exactly_one_message_of_the_studio() {
    let keymap = shipped_map();

    for binding in keymap.core_map().bindings() {
        match intent_message(binding.intent) {
            Some(message) => assert!(
                !matches!(message, DjMessage::LoadTrack { .. }),
                "the action '{}' has no message of the studio",
                binding.intent_text
            ),
            None => assert!(
                matches!(
                    binding.intent,
                    Intent::ToggleShortcutsHelp | Intent::ToggleQuickLibraryExpanded
                ),
                "only the reference of the shortcuts and the quick library are answered by the window"
            ),
        }
    }
}

#[test]
fn the_loop_of_four_beats_is_bound_to_a_key_of_both_decks() {
    let keymap = shipped_map();
    let shift = Modifiers::SHIFT;

    assert_eq!(
        keymap.resolve(Key::Named(Named::F9), shift),
        Some(Intent::ToggleLoop4 { deck: Deck::A })
    );
    assert_eq!(
        keymap.resolve(Key::Named(Named::F10), shift),
        Some(Intent::ToggleLoop4 { deck: Deck::B })
    );

    assert!(
        matches!(
            intent_message(Intent::ToggleLoop4 { deck: Deck::A }),
            Some(DjMessage::SetLoopBeats { deck: 0, beats: 4 })
        ),
        "the loop of four beats must reach the studio"
    );
    assert!(
        matches!(
            intent_message(Intent::ToggleLoop4 { deck: Deck::B }),
            Some(DjMessage::SetLoopBeats { deck: 1, beats: 4 })
        ),
        "the loop of four beats must reach the studio"
    );
}

#[test]
fn the_pads_of_the_sampler_are_bound_to_a_key() {
    let keymap = shipped_map();
    let control_and_alt = Modifiers::CTRL.union(Modifiers::ALT);

    for (number, pad) in [("1", 0u8), ("2", 1), ("3", 2), ("4", 3)] {
        assert_eq!(
            keymap.resolve(Key::Character(number.into()), control_and_alt),
            Some(Intent::TriggerSamplerPad { pad }),
            "the pad {number} of the sampler must be bound"
        );
        assert!(
            matches!(
                intent_message(Intent::TriggerSamplerPad { pad }),
                Some(DjMessage::TriggerSample { slot: message_slot }) if message_slot == pad
            ),
            "the pad {number} of the sampler must reach the studio"
        );
    }
}

#[test]
fn the_slip_and_the_quantize_of_both_decks_are_bound() {
    let keymap = shipped_map();
    let control = Modifiers::CTRL;
    let control_and_alt = Modifiers::CTRL.union(Modifiers::ALT);

    assert_eq!(
        keymap.resolve(Key::Character("q".into()), control),
        Some(Intent::ToggleQuantize { deck: Deck::A })
    );
    assert_eq!(
        keymap.resolve(Key::Character("e".into()), control),
        Some(Intent::ToggleQuantize { deck: Deck::B })
    );
    assert_eq!(
        keymap.resolve(Key::Character("s".into()), control_and_alt),
        Some(Intent::ToggleSlip { deck: Deck::A })
    );
    assert_eq!(
        keymap.resolve(Key::Character("d".into()), control_and_alt),
        Some(Intent::ToggleSlip { deck: Deck::B })
    );
}

#[test]
fn the_hot_cues_of_both_decks_are_bound() {
    let keymap = shipped_map();
    let control = Modifiers::CTRL;
    let control_and_shift = Modifiers::CTRL.union(Modifiers::SHIFT);

    // The pads of deck A and the pads of deck B stand in one row of
    // eight keys, so that the DJ reaches them with one hand.
    for (number, slot) in [("1", 0u32), ("2", 1), ("3", 2), ("4", 3)] {
        assert_eq!(
            keymap.resolve(Key::Character(number.into()), control_and_shift),
            Some(Intent::HotCue {
                deck: Deck::A,
                slot
            }),
            "the hot cue {number} of deck A must be bound"
        );
        assert_eq!(
            keymap.resolve(Key::Character(number.into()), control),
            Some(Intent::HotCue {
                deck: Deck::B,
                slot
            }),
            "the hot cue {number} of deck B must be bound"
        );
    }
}

#[test]
fn the_reference_of_the_shortcuts_is_bound_to_the_slash_key() {
    let keymap = shipped_map();
    let control = Modifiers::CTRL;

    assert_eq!(
        keymap.resolve(Key::Character("/".into()), control),
        Some(Intent::ToggleShortcutsHelp)
    );
    assert_eq!(
        keymap.resolve(Key::Character("/".into()), Modifiers::default()),
        None,
        "the slash key must not trigger the reference without the modifier"
    );
}

#[test]
fn the_quick_library_is_bound_to_the_control_b_key() {
    let keymap = shipped_map();
    let control = Modifiers::CTRL;

    assert_eq!(
        keymap.resolve(Key::Character("b".into()), control),
        Some(Intent::ToggleQuickLibraryExpanded)
    );
    assert_eq!(
        keymap.resolve(Key::Character("b".into()), Modifiers::default()),
        None,
        "the quick library must not be opened without the modifier"
    );
}

#[test]
fn no_key_of_the_shipped_map_is_bound_twice() {
    let keymap = shipped_map();
    let bindings = keymap.core_map().bindings();

    for (index, binding) in bindings.iter().enumerate() {
        for other in bindings.iter().skip(index + 1) {
            assert_ne!(
                binding.key, other.key,
                "the key '{}' is bound twice: '{}' and '{}'",
                binding.key.key, binding.intent_text, other.intent_text
            );
        }
    }
}

#[test]
fn the_copy_of_the_user_wins_over_the_shipped_bindings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("keymap.toml");
    std::fs::write(&path, "[keymap]\n\"F1\" = \"deck.B.toggle_play\"\n").unwrap();

    let (keymap, warnings) = Keymap::load(None, Some(&path));
    assert!(warnings.is_empty(), "{warnings:?}");

    assert_eq!(
        keymap.resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(Intent::TogglePlay { deck: Deck::B })
    );
    // The bindings the copy does not mention stay in place.
    assert_eq!(
        keymap.resolve(Key::Named(Named::F2), Modifiers::default()),
        Some(Intent::TogglePlay { deck: Deck::B })
    );
}

#[test]
fn a_broken_copy_of_the_user_is_reported_and_the_shipped_map_stays() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("keymap.toml");
    std::fs::write(&path, "[keymap]\n\"F1\" = \"deck.A.does_not_exist\"\n").unwrap();

    let (keymap, warnings) = Keymap::load(None, Some(&path));

    assert_eq!(warnings.len(), 1, "the broken copy must be reported");
    assert_eq!(
        keymap.resolve(Key::Named(Named::F1), Modifiers::default()),
        Some(Intent::TogglePlay { deck: Deck::A }),
        "the shipped binding must stay in place"
    );
}
