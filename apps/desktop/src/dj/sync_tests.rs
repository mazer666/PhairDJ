// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the continuous sync lock (DECK-005).
//!
//! They cover the three promises of the lock: it is engaged and
//! released by the sync button, a locked deck follows the tempo of the
//! other deck and a tempo the user sets by hand releases the lock.

use super::*;

use crate::dj::{DjMessage, EngineCommand, DECK_A, DECK_B, TEMPO_MAX, TEMPO_MIN};

/// A studio with two decks that know their tempo.
fn studio() -> DjState {
    let mut state = DjState::without_engine();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
        deck.tempo_ratio = 1.0;
    }
    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 128.0;
        deck.tempo_ratio = 1.0;
    }

    state
}

/// The last command the studio sent to the engine.
fn last_command(state: &DjState) -> Option<EngineCommand> {
    state.dispatched().last().cloned()
}

#[test]
fn a_deck_starts_without_a_sync_lock() {
    let state = studio();

    assert!(!state.deck(DECK_A).sync_locked);
    assert!(!state.deck(DECK_B).sync_locked);
}

#[test]
fn the_sync_button_engages_the_lock_of_the_deck() {
    let mut state = studio();

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    assert!(state.deck(DECK_A).sync_locked);
    assert!(!state.deck(DECK_B).sync_locked);

    // The tempo of the deck follows the tempo of the other deck: 128
    // BPM against 120 BPM is 1.0667x.
    let expected = 128.0 / 120.0;
    assert!((state.deck(DECK_A).tempo_ratio - expected).abs() < 1e-5);
}

#[test]
fn the_sync_button_releases_the_lock_again() {
    let mut state = studio();

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert!(state.deck(DECK_A).sync_locked);

    let tempo = state.deck(DECK_A).tempo_ratio;

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    assert!(!state.deck(DECK_A).sync_locked);
    // The deck keeps the tempo it had: releasing the lock does not
    // move the deck.
    assert_eq!(state.deck(DECK_A).tempo_ratio, tempo);

    let notice = state.last_notice().expect("the studio says what it did");
    assert!(notice.contains("own again"), "the notice was: {notice}");
}

#[test]
fn a_locked_deck_follows_the_tempo_of_the_other_deck() {
    let mut state = studio();

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert!(state.deck(DECK_A).sync_locked);

    // The DJ moves the tempo fader of deck B: deck A follows.
    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_B,
            ratio: 1.10,
        },
    );

    // Deck B plays at 128 BPM × 1.10, so deck A plays at 140.8 BPM
    // against its own 120 BPM.
    let expected = (128.0 * 1.10) / 120.0;
    assert!((state.deck(DECK_A).tempo_ratio - expected).abs() < 1e-5);
    assert_eq!(state.deck(DECK_B).tempo_ratio, 1.10);
}

#[test]
fn the_follow_of_a_locked_deck_reaches_the_engine() {
    // The studio with the real engine: a command is only dispatched
    // when the engine runs.
    let mut state = DjState::new();
    let ready = state.is_ready();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
    }
    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 128.0;
    }

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_B,
            ratio: 1.10,
        },
    );

    if ready {
        match last_command(&state) {
            Some(EngineCommand::SetTempoRatio { deck, ratio }) => {
                assert_eq!(deck, DECK_A);
                assert!((ratio - (128.0 * 1.10) / 120.0).abs() < 1e-5);
            }
            other => panic!("the last command was: {other:?}"),
        }
    } else {
        assert!(state.dispatched().is_empty());
    }
}

#[test]
fn a_locked_deck_follows_the_tempo_of_a_track_that_was_corrected() {
    let mut state = studio();

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert!(state.deck(DECK_A).sync_locked);

    // The tempo of deck B is halved: deck A follows the new tempo.
    let _ = update(&mut state, DjMessage::HalveBpm { deck: DECK_B });

    assert_eq!(state.deck(DECK_B).bpm, 64.0);
    let expected = 64.0 / 120.0;
    assert!((state.deck(DECK_A).tempo_ratio - expected).abs() < 1e-5);
}

#[test]
fn a_tempo_the_user_sets_releases_the_lock_of_the_deck() {
    let mut state = studio();

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert!(state.deck(DECK_A).sync_locked);

    // The DJ takes the tempo of deck A over: the deck plays on its own
    // again.
    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_A,
            ratio: 1.02,
        },
    );

    assert!(!state.deck(DECK_A).sync_locked);
    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.02);
}

#[test]
fn a_reset_tempo_releases_the_lock_of_the_deck() {
    let mut state = studio();

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert!(state.deck(DECK_A).sync_locked);

    let _ = update(&mut state, DjMessage::ResetTempo(DECK_A as usize));

    assert!(!state.deck(DECK_A).sync_locked);
    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.0);
}

#[test]
fn a_new_track_releases_the_lock_of_the_deck() {
    let mut state = studio();

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert!(state.deck(DECK_A).sync_locked);

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: PathBuf::from("/music/New Track.flac"),
                title: "New Track".to_string(),
                artist: String::new(),
                bpm: Some(124.0),
                key: None,
                track_id: None,
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        },
    );

    assert!(!state.deck(DECK_A).sync_locked);
}

#[test]
fn a_deck_that_is_not_locked_is_not_dragged_along() {
    let mut state = studio();

    // Neither deck is locked: the tempo of one deck leaves the other
    // one alone.
    let _ = update(
        &mut state,
        DjMessage::SetTempo {
            deck: DECK_B,
            ratio: 1.10,
        },
    );

    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.0);
}

#[test]
fn the_follow_of_a_locked_deck_stays_inside_the_range_the_engine_accepts() {
    let mut state = studio();

    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 400.0;
    }

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert_eq!(state.deck(DECK_A).tempo_ratio, TEMPO_MAX);

    // The tempo of deck B is doubled: deck A stays inside the range.
    let _ = update(&mut state, DjMessage::DoubleBpm { deck: DECK_B });

    assert!(state.deck(DECK_A).tempo_ratio <= TEMPO_MAX);
    assert!(state.deck(DECK_A).tempo_ratio >= 0.5);
}

#[test]
fn the_sync_stays_inside_the_range_the_engine_accepts() {
    let mut state = studio();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 100.0;
    }
    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 300.0;
    }

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert_eq!(state.deck(DECK_A).tempo_ratio, TEMPO_MAX);

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 300.0;
    }
    {
        let deck = state.deck_mut(DECK_B).unwrap();
        deck.bpm = 100.0;
    }

    // The sync button latches (DECK-005): the first press engaged the
    // lock of deck A, the second press releases it and the third press
    // syncs the deck again.
    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));
    assert_eq!(state.deck(DECK_A).tempo_ratio, TEMPO_MIN);
}

#[test]
fn a_deck_without_a_known_tempo_cannot_be_locked() {
    let mut state = DjState::without_engine();

    {
        let deck = state.deck_mut(DECK_A).unwrap();
        deck.bpm = 120.0;
    }
    // Deck B has no tempo.

    let _ = update(&mut state, DjMessage::SyncDeck(DECK_A as usize));

    assert!(!state.deck(DECK_A).sync_locked);
    assert_eq!(state.deck(DECK_A).tempo_ratio, 1.0);

    let notice = state.last_notice().expect("the studio says why");
    assert!(notice.contains("known tempo"), "the notice was: {notice}");
}
