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
