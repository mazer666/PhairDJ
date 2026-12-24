// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! macro_flow.rs — the flow from a recording to a replayed macro.
//!
//! The test walks the path a user takes: record the control changes,
//! store the macro, read it back, replay it against the deck position
//! and take a channel away from the macro while it runs.
//!
//! Requirements: MACRO-001, MACRO-002, MACRO-003, MACRO-007, MACRO-008.

use phairdj_core::types::Deck;
use phairdj_core::TrackId;
use phairdj_macros::{MacroAnchor, MacroRecorder, MacroReplay, MacroStore, RecordOutcome};

/// A recorded transition: the fader of deck A goes down while the fader
/// of deck B comes up, over four bars.
fn record_transition() -> phairdj_macros::Macro {
    let mut recorder = MacroRecorder::start(
        [TrackId::new(), TrackId::new()],
        MacroAnchor::bar(Deck::A, 32.0),
        120.0,
    )
    .expect("the recording starts");

    recorder
        .record("deck.A.fader", 1.0, 0.0)
        .expect("the first event");
    recorder
        .record("deck.B.fader", 0.0, 0.0)
        .expect("the second event");
    recorder
        .record("deck.A.fader", 0.5, 2.0)
        .expect("the third event");
    recorder
        .record("deck.B.fader", 1.0, 4.0)
        .expect("the fourth event");

    recorder.finish("Beat Drop").expect("the macro is built")
}

#[test]
fn a_recording_becomes_a_macro_with_the_events_of_the_session() {
    let macro_ = record_transition();
    assert_eq!(macro_.event_count(), 4);
    assert_eq!(macro_.name, "Beat Drop");
    assert_eq!(macro_.channels(), vec!["deck.A.fader", "deck.B.fader"]);
    assert!((macro_.duration_bars() - 4.0).abs() < 1.0e-6);
}

#[test]
fn the_macro_survives_the_store_and_the_replay_keeps_its_trajectory() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let store = MacroStore::new(directory.path().join("macros")).expect("the store opens");

    let macro_ = record_transition();
    store.save(&macro_).expect("the macro is saved");
    let stored = store.load(&macro_.id).expect("the macro is read back");
    assert_eq!(stored.events, macro_.events);

    let mut replay = MacroReplay::start(&stored, 120.0).expect("the replay starts");
    let due = replay.poll_bars(2.0);
    assert_eq!(due.len(), 3);
    assert_eq!(due[0].channel, "deck.A.fader");
    assert_eq!(due[0].value, 1.0);
    assert_eq!(due[1].channel, "deck.B.fader");
    assert_eq!(due[1].value, 0.0);
    assert_eq!(due[2].channel, "deck.A.fader");
    assert_eq!(due[2].value, 0.5);

    let due = replay.poll_bars(4.0);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].channel, "deck.B.fader");
    assert_eq!(due[0].value, 1.0);
    assert!(replay.is_finished());
}

#[test]
fn the_user_takes_the_fader_of_deck_a_away_from_the_macro() {
    let macro_ = record_transition();
    let mut replay = MacroReplay::start(&macro_, 120.0).expect("the replay starts");

    // The user grabs the fader of deck A in the second bar.
    replay.override_channel("deck.A.fader");
    assert!(replay.is_overridden("deck.A.fader"));

    let due = replay.poll_bars(2.0);
    assert!(
        due.iter().all(|event| event.channel != "deck.A.fader"),
        "the macro must not drive the channel of the user any more"
    );
    assert!(
        due.iter().any(|event| event.channel == "deck.B.fader"),
        "the other channels keep running"
    );

    let due = replay.poll_bars(4.0);
    assert!(due.iter().all(|event| event.channel != "deck.A.fader"));
    assert!(replay.is_finished());
}

#[test]
fn a_macro_keeps_its_musical_position_at_another_tempo() {
    let macro_ = record_transition();
    let mut slow = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
    let mut fast = MacroReplay::start(&macro_, 132.0).expect("the replay starts");

    // Ten percent faster: the wall clock time of the events is shorter,
    // the musical position is the same.
    assert_eq!(slow.poll_bars(4.0), fast.poll_bars(4.0));

    let mut slow_clock = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
    let mut fast_clock = MacroReplay::start(&macro_, 132.0).expect("the replay starts");
    // Four bars take eight seconds at 120 bpm and less at 132 bpm; the
    // events are the same in both cases.
    assert_eq!(slow_clock.poll_seconds(8.0).len(), 4);
    assert_eq!(
        fast_clock
            .poll_seconds(phairdj_macros::seconds_from_bars(4.0, 132.0))
            .len(),
        4
    );
}

#[test]
fn a_macro_survives_an_export_and_an_import_into_a_fresh_store() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let store = MacroStore::new(directory.path().join("macros")).expect("the store opens");
    let macro_ = record_transition();
    store.save(&macro_).expect("the macro is saved");

    let export_directory = tempfile::tempdir().expect("a temporary directory");
    let export_path = export_directory.path().join("beat-drop.json");
    store
        .export_file(&macro_, &export_path)
        .expect("the macro is exported");

    let fresh_directory = tempfile::tempdir().expect("a temporary directory");
    let fresh = MacroStore::new(fresh_directory.path().join("macros")).expect("the store opens");
    let imported = fresh
        .import_file(&export_path)
        .expect("the macro is imported");

    assert_eq!(imported.events, macro_.events);
    assert_eq!(imported.anchor.deck(), macro_.anchor.deck());

    let mut original = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
    let mut copy = MacroReplay::start(&imported, 120.0).expect("the replay starts");
    assert_eq!(original.poll_bars(4.0), copy.poll_bars(4.0));
}

#[test]
fn a_redundant_control_change_does_not_reach_the_macro() {
    let mut recorder = MacroRecorder::start(
        [TrackId::new(), TrackId::new()],
        MacroAnchor::bar(Deck::A, 0.0),
        120.0,
    )
    .expect("the recording starts");

    assert_eq!(
        recorder
            .record("deck.A.fader", 0.75, 1.0)
            .expect("the first event"),
        RecordOutcome::Recorded
    );
    assert_eq!(
        recorder
            .record("deck.A.fader", 0.75, 2.0)
            .expect("the repeated value"),
        RecordOutcome::Duplicate
    );

    let macro_ = recorder.finish("Quiet").expect("the macro is built");
    assert_eq!(macro_.event_count(), 1);
}

#[test]
fn the_store_lists_the_macros_of_the_user() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let store = MacroStore::new(directory.path().join("macros")).expect("the store opens");
    store
        .save(&record_transition())
        .expect("the macro is saved");

    let summaries = store.list().expect("the store is listed");
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].name, "Beat Drop");
    assert_eq!(summaries[0].event_count, 4);
}
