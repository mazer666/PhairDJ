// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the exchange of two bindings.
//!
//! The exchange gives the key of one action to another one and takes
//! the key of the first one in return: neither action is left without a
//! key, and the map survives the round trip through the file of the
//! user.

use super::super::keymap::{Deck, Intent, KeySpec, Keymap};

/// A map with two actions and one key each.
fn two_action_map() -> Keymap {
    Keymap::parse(
        r#"
[keymap]
"F1" = "deck.A.toggle_play"
"F5" = "deck.A.jump_to_cue"
"#,
    )
    .expect("the map must be read")
}

/// The key an action carries.
fn key_of(map: &Keymap, intent: Intent) -> Option<String> {
    map.keys_of(intent).first().map(|key| key.as_string())
}

#[test]
fn the_exchange_gives_the_key_of_the_second_action_to_the_first_one() {
    let mut map = two_action_map();

    let outcome = map
        .swap_bindings(
            Intent::TogglePlay { deck: Deck::A },
            KeySpec::plain("F5"),
            Intent::JumpToCue { deck: Deck::A },
        )
        .expect("the exchange must be possible");

    assert_eq!(
        key_of(&map, Intent::TogglePlay { deck: Deck::A }),
        Some(String::from("F5")),
        "the first action must carry the key of the second one"
    );
    assert_eq!(
        key_of(&map, Intent::JumpToCue { deck: Deck::A }),
        Some(String::from("F1")),
        "the second action must carry the key of the first one"
    );
    assert_eq!(outcome.key_for_a.as_string(), "F5");
    assert_eq!(outcome.key_for_b.as_string(), "F1");
}

#[test]
fn the_exchange_leaves_no_action_without_a_key() {
    let mut map = two_action_map();

    map.swap_bindings(
        Intent::TogglePlay { deck: Deck::A },
        KeySpec::plain("F5"),
        Intent::JumpToCue { deck: Deck::A },
    )
    .expect("the exchange must be possible");

    for intent in [
        Intent::TogglePlay { deck: Deck::A },
        Intent::JumpToCue { deck: Deck::A },
    ] {
        assert!(
            !map.keys_of(intent).is_empty(),
            "the action '{}' must keep a key",
            intent.as_string()
        );
    }
}

#[test]
fn the_exchange_is_refused_when_the_second_action_does_not_hold_the_key() {
    let mut map = two_action_map();

    let outcome = map.swap_bindings(
        Intent::TogglePlay { deck: Deck::A },
        KeySpec::plain("F9"),
        Intent::JumpToCue { deck: Deck::A },
    );

    assert!(outcome.is_none(), "the exchange must be refused");
    assert_eq!(
        key_of(&map, Intent::TogglePlay { deck: Deck::A }),
        Some(String::from("F1")),
        "the map must not have changed"
    );
}

#[test]
fn the_exchange_is_refused_when_the_first_action_has_no_key() {
    let mut map = two_action_map();

    // The action that gives its key away is one without a key: the
    // exchange would leave the other action without one.
    let outcome = map.swap_bindings(
        Intent::TogglePanicMute,
        KeySpec::plain("F5"),
        Intent::JumpToCue { deck: Deck::A },
    );

    assert!(outcome.is_none(), "the exchange must be refused");
    assert_eq!(
        key_of(&map, Intent::JumpToCue { deck: Deck::A }),
        Some(String::from("F5")),
        "the map must not have changed"
    );
}

#[test]
fn the_exchange_survives_the_round_trip_through_the_file() {
    let mut map = two_action_map();

    map.swap_bindings(
        Intent::TogglePlay { deck: Deck::A },
        KeySpec::plain("F5"),
        Intent::JumpToCue { deck: Deck::A },
    )
    .expect("the exchange must be possible");

    let text = map.to_toml();
    let back = Keymap::parse(&text).expect("the file must be read back");

    assert_eq!(
        key_of(&back, Intent::TogglePlay { deck: Deck::A }),
        Some(String::from("F5")),
        "the first action must keep its new key"
    );
    assert_eq!(
        key_of(&back, Intent::JumpToCue { deck: Deck::A }),
        Some(String::from("F1")),
        "the second action must keep its new key"
    );
}
