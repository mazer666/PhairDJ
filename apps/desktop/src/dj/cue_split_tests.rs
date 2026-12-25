// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/cue_split_tests.rs — the tests of the split cue of the studio.
//!
//! The split belongs to the cue bus of the engine: while it runs the
//! left channel of the headphones carries the cue bus and the right
//! channel carries the master bus.
//!
//! The tests cover the three promises of the switch:
//!
//!   * the switch of the interface reaches the engine and the studio
//!     shows the switch it holds;
//!   * the studio reads the split of the engine back, so that the button
//!     cannot show a state the mixer does not have;
//!   * the reopening of the audio streams restores the split of the
//!     session.
//!
//! The tests never open an audio file: the split is a property of the
//! mixer and not of the material it plays.

use std::sync::Arc;

use phairdj_audio::{Engine, EngineConfig};
use phairdj_core::config::Settings;

use super::readback_support::running;
use super::*;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// A studio without an engine.
fn headless() -> DjState {
    DjState::without_engine()
}

/// The engine of the tests, when the machine can start one.
///
/// A machine without an audio device still starts the engine, but the
/// test does not insist on it: the degradation of the studio is checked
/// in the branch that cannot start an engine.
fn engine() -> Option<Engine> {
    Engine::new(EngineConfig::default()).ok()
}

/// True when the trace holds a command of the given kind.
fn holds(trace: &[EngineCommand], wanted: &EngineCommand) -> bool {
    trace.iter().any(|command| command == wanted)
}

// ---------------------------------------------------------------------------
// The switch of the interface
// ---------------------------------------------------------------------------

#[test]
fn the_cue_bus_is_not_split_at_the_start() {
    let state = headless();

    assert!(
        !state.mixer().cue_split_enabled,
        "the headphones carry the normal blend at the start"
    );
}

#[test]
fn the_switch_of_the_split_cue_is_a_toggle() {
    let mut state = headless();

    let _ = update(&mut state, DjMessage::ToggleCueSplit);
    assert!(state.mixer().cue_split_enabled);

    let _ = update(&mut state, DjMessage::ToggleCueSplit);
    assert!(!state.mixer().cue_split_enabled);
}

#[test]
fn the_switch_of_the_split_cue_reaches_the_engine() {
    let Some(engine) = engine() else {
        let mut state = headless();
        let _ = update(&mut state, DjMessage::ToggleCueSplit);
        assert!(state.mixer().cue_split_enabled);
        return;
    };

    let engine = Arc::new(engine);
    let mut state = headless();
    state.engine = Some(Arc::clone(&engine));

    let _ = update(&mut state, DjMessage::ToggleCueSplit);

    assert!(
        engine.is_cue_split(),
        "the engine splits the cue bus when the studio says so"
    );
    assert!(
        holds(
            state.dispatched(),
            &EngineCommand::SetCueSplit { enabled: true }
        ),
        "the trace names the switch that left the interface"
    );

    let _ = update(&mut state, DjMessage::ToggleCueSplit);

    assert!(
        !engine.is_cue_split(),
        "the engine releases the split when the studio says so"
    );
    assert!(holds(
        state.dispatched(),
        &EngineCommand::SetCueSplit { enabled: false }
    ));
}

// ---------------------------------------------------------------------------
// The read-back of the engine
// ---------------------------------------------------------------------------

#[test]
fn the_split_of_the_cue_bus_is_read_back() {
    let mut state = headless();
    let mut snapshot = running();

    snapshot.cue_split_enabled = Some(true);
    state.sync_from_engine_snapshot(&snapshot);

    assert!(
        state.mixer().cue_split_enabled,
        "the studio shows the split the engine has"
    );

    snapshot.cue_split_enabled = Some(false);
    state.sync_from_engine_snapshot(&snapshot);

    assert!(
        !state.mixer().cue_split_enabled,
        "the studio shows the release the engine has"
    );
}

#[test]
fn a_studio_without_a_split_keeps_the_split_it_holds() {
    let mut state = headless();
    let mut snapshot = running();

    state.toggle_cue_split();
    snapshot.cue_split_enabled = None;

    state.sync_from_engine_snapshot(&snapshot);

    assert!(
        state.mixer().cue_split_enabled,
        "there is no split to read back: the studio invents nothing"
    );
}

#[test]
fn the_split_follows_the_engine_that_is_driven_directly() {
    let Some(engine) = engine() else {
        let state = headless();
        assert!(!state.is_ready());
        return;
    };

    let engine = Arc::new(engine);

    // The split is set on the engine itself, without the studio in
    // between: the studio has to read it back.
    engine.set_cue_split(true);

    let mut state = headless();
    state.engine = Some(engine);
    state.sync_from_engine();

    assert!(
        state.mixer().cue_split_enabled,
        "the button shows the split the engine really has"
    );
}

// ---------------------------------------------------------------------------
// The reopening of the audio streams
// ---------------------------------------------------------------------------

#[test]
fn the_reopening_restores_the_split_of_the_cue_bus() {
    let mut state = DjState::new();

    state.toggle_cue_split();

    let outcome = state.reopen_audio(&Settings::default());

    assert!(outcome.error.is_none());
    assert!(
        state.mixer().cue_split_enabled,
        "the session keeps the split across the reopening"
    );

    // The trace starts at the reopening, so every command below was sent
    // to the new engine.
    state.dispatched.clear();
    let _ = state.reopen_audio(&Settings::default());

    if !state.is_ready() {
        // Without an engine nothing was sent to it; the state of the
        // interface is the only thing the test can read.
        return;
    }

    assert!(
        holds(
            state.dispatched(),
            &EngineCommand::SetCueSplit { enabled: true }
        ),
        "the new engine gets the split of the session"
    );
}
