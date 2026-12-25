// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the keyboard map.

use super::super::keymap::{Deck, Intent, KeySpec, Keymap};

#[test]
fn the_shipped_key_map_is_read() {
    let keymap = Keymap::embedded().expect("the shipped key map must parse");
    assert!(!keymap.bindings().is_empty(), "the map must not be empty");
}

#[test]
fn every_intent_string_of_the_shipped_map_names_an_action() {
    let keymap = Keymap::embedded().expect("the shipped key map must parse");

    for binding in keymap.bindings() {
        assert!(
            Intent::parse(&binding.intent_text).is_some(),
            "the intent '{}' is unknown to the build",
            binding.intent_text
        );
        assert_eq!(
            Intent::parse(&binding.intent_text),
            Some(binding.intent),
            "the intent '{}' must read back as it is written",
            binding.intent_text
        );
    }
}

#[test]
fn every_action_of_the_vocabulary_has_a_binding() {
    let keymap = Keymap::embedded().expect("the shipped key map must parse");
    let intents = keymap.intents();

    for intent in Intent::all() {
        assert!(
            intents.contains(&intent),
            "the action '{}' has no binding",
            intent.as_string()
        );
    }
}

#[test]
fn an_unknown_intent_is_refused() {
    assert!(Intent::parse("deck.A.does_not_exist").is_none());
    assert!(Intent::parse("deck.C.toggle_play").is_none());
    assert!(Intent::parse("deck.A.hot_cue.0").is_none());
    assert!(Intent::parse("deck.A.beat_jump.2").is_none());
}

#[test]
fn the_hot_cue_pads_are_counted_from_one() {
    assert_eq!(
        Intent::parse("deck.A.hot_cue.1"),
        Some(Intent::HotCue {
            deck: Deck::A,
            slot: 0
        })
    );
    assert_eq!(
        Intent::parse("deck.A.hot_cue.8"),
        Some(Intent::HotCue {
            deck: Deck::A,
            slot: 7
        })
    );
}

#[test]
fn the_vinyl_brake_is_bound_for_both_decks() {
    assert_eq!(
        Intent::parse("deck.A.vinyl_brake"),
        Some(Intent::VinylBrake { deck: Deck::A })
    );
    assert_eq!(
        Intent::parse("deck.B.vinyl_brake"),
        Some(Intent::VinylBrake { deck: Deck::B })
    );
    assert_eq!(
        Intent::VinylBrake { deck: Deck::A }.as_string(),
        "deck.A.vinyl_brake"
    );
}

#[test]
fn the_instant_double_is_bound_for_both_decks() {
    assert_eq!(
        Intent::parse("deck.A.instant_double"),
        Some(Intent::CloneDeck { deck: Deck::A })
    );
    assert_eq!(
        Intent::parse("deck.B.instant_double"),
        Some(Intent::CloneDeck { deck: Deck::B })
    );
    assert_eq!(
        Intent::CloneDeck { deck: Deck::A }.as_string(),
        "deck.A.instant_double"
    );
    assert_eq!(
        Intent::CloneDeck { deck: Deck::B }.as_string(),
        "deck.B.instant_double"
    );
}

#[test]
fn the_zoom_of_the_phase_strip_is_bound_for_both_directions() {
    assert_eq!(
        Intent::parse("view.zoom_phase_in"),
        Some(Intent::ZoomPhaseIn)
    );
    assert_eq!(
        Intent::parse("view.zoom_phase_out"),
        Some(Intent::ZoomPhaseOut)
    );
    assert_eq!(Intent::ZoomPhaseIn.as_string(), "view.zoom_phase_in");
    assert_eq!(Intent::ZoomPhaseOut.as_string(), "view.zoom_phase_out");
}

#[test]
fn the_loop_of_four_beats_is_bound_for_both_decks() {
    assert_eq!(
        Intent::parse("deck.A.loop_4"),
        Some(Intent::ToggleLoop4 { deck: Deck::A })
    );
    assert_eq!(
        Intent::parse("deck.B.loop_4"),
        Some(Intent::ToggleLoop4 { deck: Deck::B })
    );
    assert_eq!(
        Intent::ToggleLoop4 { deck: Deck::A }.as_string(),
        "deck.A.loop_4"
    );
    assert_eq!(
        Intent::ToggleLoop4 { deck: Deck::B }.as_string(),
        "deck.B.loop_4"
    );
}

#[test]
fn the_pads_of_the_sampler_are_counted_from_one() {
    assert_eq!(
        Intent::parse("sampler.pad.1"),
        Some(Intent::TriggerSamplerPad { pad: 0 })
    );
    assert_eq!(
        Intent::parse("sampler.pad.4"),
        Some(Intent::TriggerSamplerPad { pad: 3 })
    );
    assert_eq!(
        Intent::TriggerSamplerPad { pad: 0 }.as_string(),
        "sampler.pad.1"
    );
}

#[test]
fn a_pad_of_the_sampler_that_does_not_exist_is_refused() {
    assert!(Intent::parse("sampler.pad.0").is_none());
    assert!(Intent::parse("sampler.pad.5").is_none());
    assert!(Intent::parse("sampler.pads.1").is_none());
}

#[test]
fn every_pad_of_the_sampler_has_a_binding() {
    let keymap = Keymap::embedded().expect("the shipped key map must parse");
    let intents = keymap.intents();

    for pad in 0..crate::SAMPLER_PAD_COUNT as u8 {
        let intent = Intent::TriggerSamplerPad { pad };
        assert!(
            intents.contains(&intent),
            "the action '{}' has no binding",
            intent.as_string()
        );
    }
}

#[test]
fn the_reference_of_the_shortcuts_is_bound_to_the_slash_key() {
    assert_eq!(
        Intent::parse("view.toggle_shortcuts"),
        Some(Intent::ToggleShortcutsHelp)
    );
    assert_eq!(
        Intent::ToggleShortcutsHelp.as_string(),
        "view.toggle_shortcuts"
    );

    let keymap = Keymap::embedded().expect("the shipped key map must parse");
    let spec = KeySpec::parse("Ctrl+/").expect("the key must parse");
    let binding = keymap
        .bindings()
        .iter()
        .find(|binding| binding.key == spec)
        .expect("the reference of the shortcuts must be bound");
    assert_eq!(binding.intent, Intent::ToggleShortcutsHelp);
}

#[test]
fn the_reference_of_the_shortcuts_is_the_only_binding_of_the_slash_key() {
    let keymap = Keymap::embedded().expect("the shipped key map must parse");
    let slash = keymap
        .bindings()
        .iter()
        .filter(|binding| binding.key.key == "/")
        .count();

    assert_eq!(slash, 1, "the slash key must carry one binding only");
}

#[test]
fn the_quick_library_is_bound_to_the_b_key_of_the_control_key() {
    assert_eq!(
        Intent::parse("view.toggle_quick_library"),
        Some(Intent::ToggleQuickLibraryExpanded)
    );
    assert_eq!(
        Intent::ToggleQuickLibraryExpanded.as_string(),
        "view.toggle_quick_library"
    );

    let keymap = Keymap::embedded().expect("the shipped key map must parse");
    let spec = KeySpec::parse("Ctrl+B").expect("the key must parse");
    let binding = keymap
        .bindings()
        .iter()
        .find(|binding| binding.key == spec)
        .expect("the quick library must be bound");
    assert_eq!(binding.intent, Intent::ToggleQuickLibraryExpanded);
}

#[test]
fn no_two_bindings_of_the_shipped_map_share_a_key() {
    let keymap = Keymap::embedded().expect("the shipped key map must parse");
    let bindings = keymap.bindings();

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
fn a_binding_with_an_unknown_intent_is_refused() {
    let error = Keymap::parse("[keymap]\n\"F1\" = \"deck.A.does_not_exist\"\n")
        .expect_err("the file must be refused");
    assert!(
        error.to_string().contains("does_not_exist"),
        "the error must name the intent: {error}"
    );
}

#[test]
fn a_binding_with_an_unknown_modifier_is_refused() {
    let error =
        Keymap::parse("[keymap]\n\"Hyper+F1\" = \"deck.A.toggle_play\"\n").expect_err("refused");
    assert!(
        error.to_string().contains("Hyper"),
        "the error must name the modifier: {error}"
    );
}

#[test]
fn the_copy_of_the_user_wins_over_the_shipped_bindings() {
    let mut shipped = Keymap::embedded().expect("the shipped key map must parse");
    let user = Keymap::parse("[keymap]\n\"F1\" = \"deck.B.toggle_play\"\n").expect("parse");

    shipped.merge(user);

    let binding = shipped
        .bindings()
        .iter()
        .find(|binding| binding.key.key == "F1")
        .expect("the binding must stay");
    assert_eq!(binding.intent, Intent::TogglePlay { deck: Deck::B });
    // The bindings the copy does not mention stay in place.
    assert!(shipped
        .bindings()
        .iter()
        .any(|binding| binding.key.key == "F2"));
}

// ---------------------------------------------------------------------------
// The rebinding of a key
// ---------------------------------------------------------------------------

#[test]
fn a_rebound_key_takes_the_place_of_the_old_one() {
    let mut keymap = Keymap::embedded().expect("the shipped key map must parse");
    let intent = Intent::TogglePlay { deck: Deck::A };

    let previous = keymap.rebind(intent, KeySpec::parse("Ctrl+Alt+Z").expect("the key"));

    assert_eq!(
        previous,
        Some(KeySpec::parse("F1").expect("the key")),
        "the answer must name the key the action had before"
    );

    let binding = keymap
        .bindings()
        .iter()
        .find(|binding| binding.intent == intent)
        .expect("the action must be bound");
    assert_eq!(binding.key.key, "Z");
    assert!(binding.key.control);

    assert!(
        !keymap
            .bindings()
            .iter()
            .any(|binding| binding.key.key == "F1"),
        "the old key must be free"
    );
}

#[test]
fn a_key_that_another_action_held_is_taken_away() {
    let mut keymap = Keymap::embedded().expect("the shipped key map must parse");

    // F5 is the jump to the cue point of deck A.
    keymap.rebind(
        Intent::TogglePlay { deck: Deck::A },
        KeySpec::parse("F5").expect("the key"),
    );

    assert!(
        !keymap
            .bindings()
            .iter()
            .any(|binding| binding.key.key == "F5"
                && binding.intent == Intent::JumpToCue { deck: Deck::A }),
        "the action that held the key must not fire on it any more"
    );

    let binding = keymap
        .bindings()
        .iter()
        .find(|binding| binding.key.key == "F5")
        .expect("the key must be bound");
    assert_eq!(binding.intent, Intent::TogglePlay { deck: Deck::A });
}

#[test]
fn a_character_key_without_a_modifier_may_not_be_bound() {
    assert!(
        !KeySpec::parse("a").expect("the key").may_bind(),
        "a key that carries text needs a modifier"
    );
    assert!(
        !KeySpec::parse("Shift+a").expect("the key").may_bind(),
        "the shift key alone is not enough: the DJ holds it while he types"
    );
    assert!(
        KeySpec::parse("Ctrl+a").expect("the key").may_bind(),
        "a key with a modifier may be bound"
    );
    assert!(
        !KeySpec::parse("Hyper").expect("the key").may_bind(),
        "a key the window does not know may not be bound"
    );
    assert!(
        KeySpec::parse("F5").expect("the key").may_bind(),
        "a key by name may be bound"
    );
}

#[test]
fn the_map_is_written_as_a_toml_document_and_read_back() {
    let mut keymap = Keymap::embedded().expect("the shipped key map must parse");
    keymap.rebind(
        Intent::TogglePlay { deck: Deck::A },
        KeySpec::parse("Ctrl+Alt+Z").expect("the key"),
    );

    let text = keymap.to_toml();
    let read = Keymap::parse(&text).expect("the document must be readable");

    assert_eq!(
        read.bindings().len(),
        keymap.bindings().len(),
        "the document must hold every binding"
    );
    assert_eq!(
        read.bindings()
            .iter()
            .find(|binding| binding.key.key == "Z")
            .map(|binding| binding.intent),
        Some(Intent::TogglePlay { deck: Deck::A }),
        "the document must hold the new binding"
    );
}

#[test]
fn the_overrides_of_the_user_hold_the_changed_bindings_and_the_released_keys() {
    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();

    effective.rebind(
        Intent::TogglePlay { deck: Deck::A },
        KeySpec::parse("F5").expect("the key"),
    );

    let overrides = Keymap::overrides_of(&shipped, &effective);

    assert_eq!(
        overrides
            .bindings()
            .iter()
            .find(|binding| binding.key.key == "F5")
            .map(|binding| binding.intent),
        Some(Intent::TogglePlay { deck: Deck::A }),
        "the changed key must be an override"
    );
    assert!(
        overrides.released().iter().any(|key| key == "F1"),
        "the key the action had before must be released"
    );
    assert!(
        !overrides.released().iter().any(|key| key == "F5"),
        "the key of the override must not be released"
    );

    // The overrides reproduce the map that is in force.
    let mut rebuilt = shipped.clone();
    rebuilt.merge(overrides);
    assert_eq!(
        rebuilt
            .bindings()
            .iter()
            .find(|binding| binding.key.key == "F5")
            .map(|binding| binding.intent),
        Some(Intent::TogglePlay { deck: Deck::A }),
        "the rebuilt map must carry the new binding"
    );
    assert!(
        !rebuilt
            .bindings()
            .iter()
            .any(|binding| binding.key.key == "F1"),
        "the rebuilt map must not carry the old binding"
    );
}

#[test]
fn a_released_key_loses_its_shipped_binding() {
    let mut shipped = Keymap::embedded().expect("the shipped key map must parse");
    let user = Keymap::parse("released = [\"F1\"]\n").expect("the file must be readable");

    shipped.merge(user);

    assert!(
        !shipped
            .bindings()
            .iter()
            .any(|binding| binding.key.key == "F1"),
        "the released key must not be bound any more"
    );
    assert!(
        shipped
            .bindings()
            .iter()
            .any(|binding| binding.key.key == "F2"),
        "the other bindings must stay in place"
    );
}

#[test]
fn the_map_of_the_user_is_written_with_the_permissions_of_a_private_file() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let path = directory.path().join("keymap.toml");

    let keymap = Keymap::parse("[keymap]\n\"Ctrl+Alt+Z\" = \"deck.A.toggle_play\"\n")
        .expect("the map must be readable");
    keymap.save_to(&path).expect("the map must be written");

    assert!(path.exists(), "the file must exist");
    assert!(
        !path.with_extension("toml.tmp").exists(),
        "the temporary file must be gone"
    );

    let read = Keymap::parse(&std::fs::read_to_string(&path).expect("the file")).expect("read");
    assert_eq!(read.bindings().len(), 1);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mode = std::fs::metadata(&path)
            .expect("the file")
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            0o600,
            "the file must belong to the user alone"
        );
    }
}
