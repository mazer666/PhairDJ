// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! loop_region.rs — Integration test of the loop region read-back.
//!
//! The test drives the public `phairdj_audio::Engine` API and therefore
//! exercises the whole path: Rust facade → `extern "C"` binding → C++ engine.
//! No mock and no stub is involved; the shared library is linked dynamically
//! by `build.rs`.
//!
//! The engine is created with the default configuration.  On a machine
//! without an audio device the native engine still starts (the output
//! backend is skipped), so the test also runs in a headless sandbox.
//!
//! The loop region is a property of the deck and not of the material it
//! plays, so the test needs neither a track nor a rendered block.

use phairdj_audio::{BridgeError, Engine, EngineConfig};

/// In-point of the test region.
const LOOP_START: u64 = 1024;

/// Out-point of the test region.
const LOOP_END: u64 = 4096;

/// Create an engine for the test.
fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("engine creation must succeed")
}

// ---------------------------------------------------------------------------
// The API
// ---------------------------------------------------------------------------

#[test]
fn a_deck_without_a_loop_reports_no_region() {
    let engine = engine();

    assert_eq!(engine.loop_region(0), None);
    assert_eq!(engine.loop_region(1), None);
}

#[test]
fn an_enabled_loop_is_read_back() {
    let engine = engine();

    assert!(engine.set_loop(0, LOOP_START, LOOP_END, true).is_ok());

    assert_eq!(engine.loop_region(0), Some((LOOP_START, LOOP_END)));
}

#[test]
fn the_two_decks_hold_their_own_region() {
    let engine = engine();

    assert!(engine.set_loop(0, LOOP_START, LOOP_END, true).is_ok());

    assert_eq!(engine.loop_region(0), Some((LOOP_START, LOOP_END)));
    assert_eq!(engine.loop_region(1), None);

    assert!(engine
        .set_loop(1, LOOP_START * 2, LOOP_END * 2, true)
        .is_ok());

    assert_eq!(engine.loop_region(0), Some((LOOP_START, LOOP_END)));
    assert_eq!(engine.loop_region(1), Some((LOOP_START * 2, LOOP_END * 2)));
}

#[test]
fn removing_the_loop_removes_the_region() {
    let engine = engine();

    assert!(engine.set_loop(0, LOOP_START, LOOP_END, true).is_ok());
    assert!(engine.loop_region(0).is_some());

    assert!(engine.clear_loop(0).is_ok());

    assert_eq!(engine.loop_region(0), None);
}

#[test]
fn releasing_the_loop_removes_the_region() {
    let engine = engine();

    assert!(engine.set_loop(0, LOOP_START, LOOP_END, true).is_ok());
    assert!(engine.loop_region(0).is_some());

    // The same region, but released.
    assert!(engine.set_loop(0, LOOP_START, LOOP_END, false).is_ok());

    assert_eq!(engine.loop_region(0), None);
}

#[test]
fn an_invalid_deck_index_reports_no_region() {
    let engine = engine();

    assert_eq!(engine.loop_region(9), None);
    assert!(matches!(
        engine.set_loop(9, LOOP_START, LOOP_END, true),
        Err(BridgeError::InvalidArg)
    ));
}
