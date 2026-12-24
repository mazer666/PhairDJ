// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the key lock of a deck.
//!
//! The key lock (master tempo) lets a deck change its tempo without
//! changing the musical key of the track (DECK-006).  The tests cover
//! the switch itself, the command that leaves the interface for the
//! engine and the release that a new track brings.

use super::*;

use phairdj_audio::EngineConfig;

/// A track for the tests.
fn track(title: &str) -> LoadedTrack {
    LoadedTrack {
        path: PathBuf::from(format!("/music/{title}.flac")),
        title: title.to_string(),
        artist: "Artist".to_string(),
        bpm: Some(124.0),
        key: Some("Am".to_string()),
        track_id: None,
        content_hash: None,
        loudness: LoudnessMeasurement::none(),
    }
}

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// The key lock commands of a state, in the order they were dispatched.
fn key_lock_commands(state: &DjState) -> Vec<EngineCommand> {
    state
        .dispatched()
        .iter()
        .filter(|command| matches!(command, EngineCommand::SetKeyLock { .. }))
        .cloned()
        .collect()
}

#[test]
fn a_new_deck_has_no_key_lock() {
    let state = headless();

    assert!(!state.deck(DECK_A).key_lock);
    assert!(!state.deck(DECK_B).key_lock);
}

#[test]
fn the_key_lock_of_a_deck_is_switched_on_and_off() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::ToggleKeyLock(0));
    assert!(state.deck(DECK_A).key_lock);
    // The other deck keeps its own state.
    assert!(!state.deck(DECK_B).key_lock);

    let _ = update(&mut state, DjMessage::ToggleKeyLock(0));
    assert!(!state.deck(DECK_A).key_lock);
}

#[test]
fn the_key_lock_of_an_unknown_deck_changes_nothing() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::ToggleKeyLock(7));

    assert!(!state.deck(DECK_A).key_lock);
    assert!(!state.deck(DECK_B).key_lock);
    assert!(state.errors().is_empty());
}

#[test]
fn the_key_lock_leaves_a_command_for_the_engine() {
    // The commands are only dispatched when the engine runs.
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(&mut state, DjMessage::ToggleKeyLock(1));
    assert!(state.deck(DECK_B).key_lock);

    let _ = update(&mut state, DjMessage::ToggleKeyLock(1));
    assert!(!state.deck(DECK_B).key_lock);

    if ready {
        assert_eq!(
            key_lock_commands(&state),
            vec![
                EngineCommand::SetKeyLock {
                    deck: DECK_B,
                    enabled: true
                },
                EngineCommand::SetKeyLock {
                    deck: DECK_B,
                    enabled: false
                },
            ]
        );
    } else {
        assert!(state.dispatched().is_empty());
    }
}

#[test]
fn a_new_track_releases_the_key_lock_of_the_deck() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::ToggleKeyLock(0));
    assert!(state.deck(DECK_A).key_lock);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track("Blue Monday"),
        },
    );

    // The key of the new track is not the key of the old one: the deck
    // plays vinyl-style again.
    assert!(!state.deck(DECK_A).key_lock);
    // The other deck keeps its own lock.
    let _ = update(&mut state, DjMessage::ToggleKeyLock(1));
    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track("Purple Rain"),
        },
    );
    assert!(state.deck(DECK_B).key_lock);
}

#[test]
fn the_key_lock_releases_the_key_lock_of_the_engine_on_a_new_track() {
    // The engine has to be told about the release, otherwise the engine
    // still preserves the key while the interface says it does not.
    let mut state = DjState::new();
    let ready = state.is_ready();

    let _ = update(&mut state, DjMessage::ToggleKeyLock(0));
    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: track("Blue Monday"),
        },
    );

    assert!(!state.deck(DECK_A).key_lock);

    if ready {
        assert_eq!(
            key_lock_commands(&state),
            vec![
                EngineCommand::SetKeyLock {
                    deck: DECK_A,
                    enabled: true
                },
                EngineCommand::SetKeyLock {
                    deck: DECK_A,
                    enabled: false
                },
            ]
        );
    } else {
        assert!(state.dispatched().is_empty());
    }
}

#[test]
fn the_engine_reports_the_key_lock_of_a_deck() {
    // The engine needs an audio device.  On a machine without one the
    // studio must still start; the check below then proves that the
    // degradation is graceful.
    let Ok(engine) = Engine::new(EngineConfig::default()) else {
        let state = headless();
        assert!(!state.is_ready());
        return;
    };

    assert!(!engine.is_key_lock(DECK_A));
    assert!(engine.set_key_lock(DECK_A, true).is_ok());
    assert!(engine.is_key_lock(DECK_A));
    assert!(engine.set_key_lock(DECK_A, false).is_ok());
    assert!(!engine.is_key_lock(DECK_A));
}
