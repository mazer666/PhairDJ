// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! cue_split.rs — Integration test of the split cue of the cue bus.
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
//! The split cue is a property of the mixer and not of the material it
//! plays, so the test needs neither a track nor a rendered block.

use phairdj_audio::{Engine, EngineConfig};

/// Create an engine for the test.
fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("engine creation must succeed")
}

// ---------------------------------------------------------------------------
// The switch
// ---------------------------------------------------------------------------

#[test]
fn a_fresh_engine_does_not_split_the_cue() {
    let engine = engine();
    assert!(!engine.is_cue_split());
}

#[test]
fn the_split_cue_can_be_engaged_and_released() {
    let engine = engine();

    engine.set_cue_split(true);
    assert!(engine.is_cue_split());

    engine.set_cue_split(false);
    assert!(!engine.is_cue_split());
}

#[test]
fn the_split_cue_survives_a_repeated_switch() {
    let engine = engine();

    for _ in 0..4 {
        engine.set_cue_split(true);
        assert!(engine.is_cue_split());
        engine.set_cue_split(false);
        assert!(!engine.is_cue_split());
    }
}

// ---------------------------------------------------------------------------
// The cue render
// ---------------------------------------------------------------------------

#[test]
fn the_cue_render_stays_finite_with_the_split_cue_engaged() {
    let engine = engine();
    engine.set_cue_split(true);

    let block = engine
        .render_cue_block(256)
        .expect("the cue render must succeed");
    assert_eq!(block.len(), 512);
    for sample in block {
        assert!(sample.is_finite(), "the cue render must not produce NaN");
        assert_eq!(sample, 0.0, "an empty engine renders silence");
    }
}
