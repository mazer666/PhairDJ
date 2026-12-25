// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! The tests of the transition macros of the studio.
//!
//! They cover the three promises the macro strip makes to the user:
//!
//!   * a recording catches the moves of the user and becomes one macro
//!     in the store (MACRO-001, MACRO-002),
//!   * the replay of a macro drives the very controls the user drives
//!     (MACRO-003),
//!   * a control the user grabs during the replay is not driven by the
//!     macro any more (MACRO-007).

use super::*;
use phairdj_core::macro_channels;
use phairdj_macros::MacroSummary;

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

/// The macros of the store of a studio.
fn saved(state: &DjState) -> Vec<MacroSummary> {
    state.macros().saved_macros().to_vec()
}

#[test]
fn a_recording_catches_the_moves_of_the_user() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    assert!(state.macros().is_recording());

    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::SetCrossfader { value: 0.75 });
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    assert!(!state.macros().is_recording());
    assert_eq!(saved(&state).len(), 1);

    let macro_ = state
        .macros()
        .saved_macros()
        .first()
        .expect("the macro of the recording");
    assert_eq!(macro_.event_count, 2);
    assert_eq!(macro_.name, "Macro 1");
}

#[test]
fn the_saved_macro_lives_in_the_store_of_the_user() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let id = saved(&state)
        .first()
        .expect("the macro of the recording")
        .id
        .clone();

    let document = root.path().join("macros").join(format!("{id}.json"));
    assert!(document.exists(), "the macro must be a document on disk");
    assert!(
        std::fs::read_to_string(&document)
            .expect("the document is readable")
            .contains("deck.0.fader"),
        "the document must name the channel of the event"
    );
}

#[test]
fn a_recording_without_a_change_saves_nothing() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    assert!(saved(&state).is_empty());
    assert!(
        state.last_error().is_some(),
        "the studio must say that nothing was saved"
    );
}

#[test]
fn a_recording_without_a_tempo_is_refused() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = DjState::without_engine();
    state.set_macro_root(root.path().join("macros"));

    let _ = update(&mut state, DjMessage::StartMacroRecord);

    assert!(!state.macros().is_recording());
    assert!(
        state.last_error().is_some(),
        "the studio must say that the tempo is unknown"
    );
}

#[test]
fn the_replay_drives_the_controls_of_the_deck() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    // A macro that pulls the fader of deck A down and moves the
    // crossfader to the right.
    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::SetCrossfader { value: 0.75 });
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let id = saved(&state)
        .first()
        .expect("the macro of the recording")
        .id
        .clone();

    // The fader is back at its place before the replay starts.
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 1.0,
        },
    );
    let _ = update(&mut state, DjMessage::SetCrossfader { value: 0.5 });

    let _ = update(&mut state, DjMessage::StartMacroReplay(id.clone()));
    assert!(state.macros().is_replaying());

    // The tick of the studio asks the replay for the due events.
    state.tick_macros(2.0);

    assert_eq!(state.deck(DECK_A).fader, 0.25);
    assert_eq!(state.mixer().crossfader, 0.75);
}

#[test]
fn the_user_takes_a_channel_away_from_the_running_macro() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let id = saved(&state)
        .first()
        .expect("the macro of the recording")
        .id
        .clone();

    let _ = update(&mut state, DjMessage::StartMacroReplay(id));

    // The user grabs the fader of deck A during the replay.
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.9,
        },
    );

    assert_eq!(
        state.macros().overridden_channels(),
        vec!["deck.0.fader".to_string()],
        "the channel of the fader must belong to the user"
    );

    // The macro no longer drives that channel: the value of the user
    // stays.
    state.tick_macros(2.0);
    assert_eq!(state.deck(DECK_A).fader, 0.9);
}

#[test]
fn the_channels_the_user_did_not_touch_keep_being_driven() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::SetCrossfader { value: 0.75 });
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let id = saved(&state)
        .first()
        .expect("the macro of the recording")
        .id
        .clone();

    let _ = update(&mut state, DjMessage::StartMacroReplay(id));

    // The user grabs the fader of deck A only.
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.9,
        },
    );

    state.tick_macros(2.0);

    assert_eq!(
        state.deck(DECK_A).fader,
        0.9,
        "the fader belongs to the user"
    );
    assert_eq!(
        state.mixer().crossfader,
        0.75,
        "the crossfader still belongs to the macro"
    );
}

#[test]
fn a_stopped_replay_leaves_the_value_of_the_user_alone() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let id = saved(&state)
        .first()
        .expect("the macro of the recording")
        .id
        .clone();

    let _ = update(&mut state, DjMessage::StartMacroReplay(id));
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.9,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroReplay);

    state.tick_macros(2.0);

    assert!(!state.macros().is_replaying());
    assert_eq!(state.deck(DECK_A).fader, 0.9);
}

#[test]
fn a_macro_is_removed_from_the_store() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let id = saved(&state)
        .first()
        .expect("the macro of the recording")
        .id
        .clone();

    let _ = update(&mut state, DjMessage::DeleteMacro(id.clone()));

    assert!(saved(&state).is_empty());
    assert!(
        !root
            .path()
            .join("macros")
            .join(format!("{id}.json"))
            .exists(),
        "the document of the macro must be gone"
    );
}

#[test]
fn a_macro_that_is_not_in_the_store_is_reported() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(
        &mut state,
        DjMessage::StartMacroReplay("macro-that-does-not-exist".to_string()),
    );

    assert!(!state.macros().is_replaying());
    assert!(state.last_error().is_some());
}

#[test]
fn the_name_of_a_channel_names_the_deck_and_the_control() {
    // The names of the channels live in the core crate, so that the
    // studio, the bridge of the agents and the schema of the tool
    // `create_macro` cannot disagree about them (PLUG-007, MACRO-008).
    assert_eq!(macro_channels::fader(DECK_A), "deck.0.fader");
    assert_eq!(macro_channels::fader(DECK_B), "deck.1.fader");
    assert_eq!(macro_channels::eq_band(DECK_A, 0), "deck.0.eq.low");
    assert_eq!(macro_channels::eq_band(DECK_B, 1), "deck.1.eq.mid");
    assert_eq!(macro_channels::eq_band(DECK_B, 2), "deck.1.eq.high");
    assert_eq!(macro_channels::filter(DECK_A), "deck.0.filter");
    assert_eq!(macro_channels::CROSSFADER, "crossfader");
}

#[test]
fn the_resonance_of_the_filter_of_a_deck_is_a_channel_of_the_studio() {
    // The resonance is a control of the studio since the mixer of the
    // engine carries it; the channel that drives it has to be the one of
    // the core crate, or the bridge would refuse a macro that drives it
    // (PLUG-007).
    assert_eq!(
        macro_channels::filter_resonance(DECK_A),
        "deck.0.filter_resonance"
    );
    assert_eq!(
        macro_channels::filter_resonance(DECK_B),
        "deck.1.filter_resonance"
    );
    assert!(macro_channels::is_curated(&macro_channels::filter_resonance(
        DECK_A
    )));
}

// ---------------------------------------------------------------------------
// The name of the macro
// ---------------------------------------------------------------------------

#[test]
fn the_name_the_user_typed_is_the_name_of_the_macro() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(
        &mut state,
        DjMessage::MacroNameChanged("Filter sweep".to_string()),
    );
    assert_eq!(state.macros().macro_name_input(), "Filter sweep");

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let macros = saved(&state);
    let macro_ = macros.first().expect("the macro of the recording");
    assert_eq!(macro_.name, "Filter sweep");
}

#[test]
fn a_macro_without_a_name_is_named_by_the_studio() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let macros = saved(&state);
    let macro_ = macros.first().expect("the macro of the recording");
    assert_eq!(macro_.name, "Macro 1");
}

#[test]
fn a_name_that_holds_only_spaces_is_no_name() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(&mut state, DjMessage::MacroNameChanged("   ".to_string()));

    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    let macros = saved(&state);
    let macro_ = macros.first().expect("the macro of the recording");
    assert_eq!(macro_.name, "Macro 1");
}

#[test]
fn the_name_is_forgotten_when_the_macro_is_saved() {
    let root = TempDir::new().expect("a temporary directory");
    let mut state = studio(&root);

    let _ = update(
        &mut state,
        DjMessage::MacroNameChanged("Filter sweep".to_string()),
    );
    let _ = update(&mut state, DjMessage::StartMacroRecord);
    let _ = update(
        &mut state,
        DjMessage::SetFader {
            deck: DECK_A,
            value: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::StopMacroRecord);

    assert_eq!(state.macros().macro_name_input(), "");
}
