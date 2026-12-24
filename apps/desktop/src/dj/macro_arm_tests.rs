// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/macro_arm_tests.rs — the tests of the armed macro (MACRO-003).
//!
//! An armed macro waits for the boundary of a track: the start of the
//! next phrase, or the next downbeat of the beatgrid when the track has
//! no phrases.  The tests cover the arming itself, the firing when the
//! playhead reaches the boundary and the taking back of the arming.

use super::phrases::PhraseMarker;
use super::test_support::RATE;
use super::*;
use tempfile::TempDir;

/// A studio without an engine, with a track on deck A.
///
/// The track carries a tempo, so that the studio has an anchor for the
/// macros.
fn studio(root: &TempDir) -> DjState {
    let mut state = DjState::without_engine();
    state.set_macro_root(root.path().join("macros"));

    let _ = update(
        &mut state,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: std::path::PathBuf::from("/music/Blue Monday.flac"),
                title: "Blue Monday".to_string(),
                artist: "Artist".to_string(),
                bpm: Some(120.0),
                key: None,
                track_id: None,
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        },
    );

    state
}

/// A macro in the store of the studio.
fn recorded_macro(state: &mut DjState) -> String {
    let _ = update(state, DjMessage::StartMacroRecord);
    let _ = update(
        state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(state, DjMessage::StopMacroRecord);

    state
        .macros()
        .saved_macros()
        .first()
        .expect("the macro of the recording")
        .id
        .clone()
}

/// The phrases of a deck: a verse and a drop behind it.
fn phrases() -> Vec<PhraseMarker> {
    vec![
        PhraseMarker {
            kind: SectionKind::Verse,
            label: "Verse".to_string(),
            start_seconds: 0.0,
            end_seconds: 1.0,
            start_frame: 0,
            confidence: 0.5,
        },
        PhraseMarker {
            kind: SectionKind::Drop,
            label: "Drop 1".to_string(),
            start_seconds: 1.0,
            end_seconds: 2.0,
            start_frame: RATE as u64,
            confidence: 0.9,
        },
    ]
}

/// Put the phrases on a deck.
fn set_phrases(state: &mut DjState, markers: Vec<PhraseMarker>) {
    *state
        .phrase_slot_mut(DECK_A)
        .expect("the phrases of deck A") = markers;
}

/// Move the playhead of a deck.
fn set_position(state: &mut DjState, frame: u64) {
    state.deck_mut(DECK_A).expect("deck A").position_frames = frame;
}

#[test]
fn an_armed_macro_waits_for_the_next_phrase_of_the_deck() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);
    let id = recorded_macro(&mut state);

    set_phrases(&mut state, phrases());
    set_position(&mut state, 0);

    let _ = update(
        &mut state,
        DjMessage::ArmMacroAtPhrase {
            id: id.clone(),
            deck: DECK_A,
        },
    );

    let armed = state.armed_macro().expect("the macro is armed");
    assert_eq!(armed.macro_id, id);
    assert_eq!(armed.deck, DECK_A);
    assert_eq!(armed.target_frame, RATE as u64);
    assert_eq!(armed.target_label, "Drop 1");
}

#[test]
fn an_armed_macro_fires_when_the_playhead_reaches_the_boundary() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);
    let id = recorded_macro(&mut state);

    set_phrases(&mut state, phrases());
    set_position(&mut state, 0);

    let _ = update(&mut state, DjMessage::ArmMacroAtPhrase { id, deck: DECK_A });

    // The playhead has not reached the boundary yet: nothing happens.
    set_position(&mut state, RATE as u64 - 1);
    let _ = update(&mut state, DjMessage::Tick);

    assert!(!state.macros().is_replaying());
    assert!(state.armed_macro().is_some());

    // The playhead crosses the boundary: the macro fires by itself.
    set_position(&mut state, RATE as u64);
    let _ = update(&mut state, DjMessage::Tick);

    assert!(state.macros().is_replaying(), "the macro must fire");
    assert!(state.armed_macro().is_none(), "the macro waits no longer");
}

#[test]
fn a_track_without_phrases_waits_for_the_next_downbeat_of_the_beatgrid() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);
    let id = recorded_macro(&mut state);

    // The deck has a grid of 120 BPM and no phrase: the next downbeat
    // is half a second ahead.
    let deck = state.deck_mut(DECK_A).expect("deck A");
    deck.first_beat_frame = Some(0);
    deck.sample_rate = RATE;
    set_position(&mut state, 0);

    let _ = update(&mut state, DjMessage::ArmMacroAtPhrase { id, deck: DECK_A });

    let armed = state.armed_macro().expect("the macro is armed");
    assert_eq!(armed.target_frame, RATE as u64 / 2);
    assert_eq!(armed.target_label, "the next downbeat");
}

#[test]
fn a_deck_without_a_grid_and_without_phrases_cannot_arm_a_macro() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);
    let id = recorded_macro(&mut state);

    let deck = state.deck_mut(DECK_A).expect("deck A");
    deck.first_beat_frame = None;
    deck.sample_rate = 0;
    set_position(&mut state, 0);

    let _ = update(&mut state, DjMessage::ArmMacroAtPhrase { id, deck: DECK_A });

    assert!(state.armed_macro().is_none());
    assert!(
        state
            .last_notice()
            .unwrap_or_default()
            .contains("no phrases and no beatgrid"),
        "the studio has to say why the macro was not armed"
    );
}

#[test]
fn an_armed_macro_can_be_taken_back() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);
    let id = recorded_macro(&mut state);

    set_phrases(&mut state, phrases());
    set_position(&mut state, 0);

    let _ = update(&mut state, DjMessage::ArmMacroAtPhrase { id, deck: DECK_A });
    assert!(state.armed_macro().is_some());

    let _ = update(&mut state, DjMessage::CancelArmedMacro);
    assert!(state.armed_macro().is_none());

    // The macro does not fire any more.
    set_position(&mut state, RATE as u64 * 2);
    let _ = update(&mut state, DjMessage::Tick);

    assert!(!state.macros().is_replaying());
}

#[test]
fn a_macro_that_is_not_in_the_store_cannot_be_armed() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    set_phrases(&mut state, phrases());
    set_position(&mut state, 0);

    let _ = update(
        &mut state,
        DjMessage::ArmMacroAtPhrase {
            id: "there-is-no-such-macro".to_string(),
            deck: DECK_A,
        },
    );

    assert!(state.armed_macro().is_none());
    assert!(state.last_error().is_some());
}
