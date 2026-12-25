// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the revert of one action to the shipped binding.
//!
//! The revert is the way back for a single line of the reference of the
//! shortcuts: the action gets the key the application ships with and the
//! change of the user is released.

use super::super::keymap::{Deck, Intent, KeySpec, Keymap};

/// The action of the play button of deck A.
fn toggle_play() -> Intent {
    Intent::TogglePlay { deck: Deck::A }
}

/// The action of the jump to the cue point of deck A.
fn jump_to_cue() -> Intent {
    Intent::JumpToCue { deck: Deck::A }
}

#[test]
fn the_revert_brings_the_shipped_key_back() {
    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();
    effective.rebind(
        toggle_play(),
        KeySpec::parse("Ctrl+Alt+Z").expect("the key"),
    );

    let outcome = effective.revert_intent(&shipped, toggle_play());

    assert_eq!(
        outcome.restored_keys,
        vec![KeySpec::parse("F1").expect("the key")],
        "the answer must name the key the action carries again"
    );
    assert_eq!(
        effective.keys_of(toggle_play()),
        vec![KeySpec::parse("F1").expect("the key")],
        "the action must carry the shipped key again"
    );
    assert!(
        !effective
            .keys_of(toggle_play())
            .iter()
            .any(|key| key.key == "Z"),
        "the custom key must be free again"
    );
}

#[test]
fn the_revert_keeps_the_other_changes_of_the_user() {
    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();
    effective.rebind(
        toggle_play(),
        KeySpec::parse("Ctrl+Alt+Z").expect("the key"),
    );
    effective.rebind(
        jump_to_cue(),
        KeySpec::parse("Ctrl+Alt+Y").expect("the key"),
    );

    effective.revert_intent(&shipped, toggle_play());

    assert_eq!(
        effective.keys_of(jump_to_cue()),
        vec![KeySpec::parse("Ctrl+Alt+Y").expect("the key")],
        "the other change of the user must stay in place"
    );
    assert!(
        effective.is_customized(&shipped, jump_to_cue()),
        "the other action must still carry a change"
    );
    assert!(
        !effective.is_customized(&shipped, toggle_play()),
        "the reverted action must not carry a change any more"
    );
}

#[test]
fn the_revert_takes_the_shipped_key_back_from_the_action_that_held_it() {
    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();

    // The play button of deck A takes the key of the jump to the cue
    // point of deck A.
    effective.rebind(toggle_play(), KeySpec::parse("F5").expect("the key"));
    assert!(
        effective.keys_of(jump_to_cue()).is_empty(),
        "the action that lost the key must not fire on it any more"
    );

    let outcome = effective.revert_intent(&shipped, jump_to_cue());

    assert_eq!(
        outcome.displaced,
        vec![(toggle_play(), KeySpec::parse("F5").expect("the key"))],
        "the answer must name the action that lost the key"
    );
    assert_eq!(
        effective.keys_of(jump_to_cue()),
        vec![KeySpec::parse("F5").expect("the key")],
        "the action must carry the shipped key again"
    );
    assert!(
        effective.keys_of(toggle_play()).is_empty(),
        "the action that held the key must have no key any more"
    );
}

#[test]
fn the_revert_frees_the_key_the_custom_binding_held() {
    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();
    effective.rebind(
        toggle_play(),
        KeySpec::parse("Ctrl+Alt+Z").expect("the key"),
    );

    let outcome = effective.revert_intent(&shipped, toggle_play());

    assert_eq!(outcome.freed_keys.len(), 1, "the custom key must be free");
    assert!(
        outcome.freed_keys[0].key == "Z",
        "the freed key must be the custom one"
    );
}

#[test]
fn the_revert_restores_every_shipped_key_of_the_action() {
    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();

    // The quantize of deck A is shipped with two keys.
    let intent = Intent::ToggleQuantize { deck: Deck::A };
    assert_eq!(
        shipped.keys_of(intent).len(),
        2,
        "the action must be shipped with two keys"
    );

    effective.rebind(intent, KeySpec::parse("Ctrl+Alt+Z").expect("the key"));
    effective.revert_intent(&shipped, intent);

    assert_eq!(
        effective.keys_of(intent).len(),
        2,
        "both shipped keys must come back"
    );
    assert!(
        !effective.is_customized(&shipped, intent),
        "the action must not carry a change any more"
    );
}

#[test]
fn the_overrides_of_the_user_hold_no_change_after_the_revert() {
    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();
    effective.rebind(
        toggle_play(),
        KeySpec::parse("Ctrl+Alt+Z").expect("the key"),
    );

    effective.revert_intent(&shipped, toggle_play());

    let overrides = Keymap::overrides_of(&shipped, &effective);
    assert!(
        overrides.bindings().is_empty(),
        "the file of the user must hold no binding"
    );
    assert!(
        overrides.released().is_empty(),
        "the file of the user must release no key"
    );
}

#[test]
fn the_revert_is_written_into_the_file_of_the_user_and_read_back() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let path = directory.path().join("keymap.toml");

    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();
    effective.rebind(
        toggle_play(),
        KeySpec::parse("Ctrl+Alt+Z").expect("the key"),
    );

    effective.revert_intent(&shipped, toggle_play());
    Keymap::overrides_of(&shipped, &effective)
        .save_to(&path)
        .expect("the map must be written");

    assert!(path.exists(), "the file must exist");
    assert!(
        !path.with_extension("toml.tmp").exists(),
        "the temporary file must be gone"
    );

    // The file holds no change, and the map that is in force is the
    // shipped one again.
    let mut rebuilt = shipped.clone();
    rebuilt.merge(Keymap::parse(&std::fs::read_to_string(&path).expect("the file")).expect("read"));
    assert_eq!(
        rebuilt.keys_of(toggle_play()),
        shipped.keys_of(toggle_play()),
        "the shipped binding must be in force again"
    );
}

#[test]
fn the_revert_releases_the_key_the_custom_binding_held() {
    let shipped = Keymap::embedded().expect("the shipped key map must parse");
    let mut effective = shipped.clone();

    // The play button of deck A takes the key of the jump to the cue
    // point of deck A; the jump loses its key.
    effective.rebind(toggle_play(), KeySpec::parse("F5").expect("the key"));
    effective.revert_intent(&shipped, toggle_play());

    let overrides = Keymap::overrides_of(&shipped, &effective);
    assert!(
        overrides.released().iter().any(|key| key == "F5"),
        "the key of the other action must stay released"
    );
    assert!(
        !overrides.released().iter().any(|key| key == "F1"),
        "the shipped key of the reverted action must not be released"
    );
}
