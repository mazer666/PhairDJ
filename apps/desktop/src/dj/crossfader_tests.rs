// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the curve of the crossfader (MIXER-003).
//!
//! They cover the three promises of the curve:
//!
//!   * the curve of the session belongs to the user: a click on a pill
//!     changes the curve of the studio and of the engine;
//!   * the curve of the settings is used at the start of the application;
//!   * the curve survives the opening of the audio streams again.

use phairdj_audio::CrossfaderCurve;
use phairdj_core::config::Settings;

use super::*;

/// A studio that runs without an engine.
///
/// The studio is the same on a machine without an audio device: the
/// curve belongs to the session, not to the engine.
fn headless() -> DjState {
    DjState::without_engine()
}

#[test]
fn the_message_changes_the_curve_of_the_studio() {
    let mut state = headless();

    let _ = update(
        &mut state,
        DjMessage::SetCrossfaderCurve(CrossfaderCurve::ScratchCut),
    );

    assert_eq!(state.crossfader_curve(), CrossfaderCurve::ScratchCut);

    let _ = update(
        &mut state,
        DjMessage::SetCrossfaderCurve(CrossfaderCurve::Linear),
    );

    assert_eq!(state.crossfader_curve(), CrossfaderCurve::Linear);
}

#[test]
fn the_curve_reaches_the_engine() {
    // The engine needs an audio device.  On a machine without one the
    // studio still keeps the curve of the user.
    let mut state = DjState::new();

    let _ = update(
        &mut state,
        DjMessage::SetCrossfaderCurve(CrossfaderCurve::Linear),
    );

    assert_eq!(state.crossfader_curve(), CrossfaderCurve::Linear);

    let Some(engine) = state.engine() else {
        return;
    };

    assert_eq!(engine.crossfader_curve(), CrossfaderCurve::Linear);
}

#[test]
fn the_curve_is_kept_when_the_audio_streams_are_opened_again() {
    let mut state = DjState::new();
    let _ = update(
        &mut state,
        DjMessage::SetCrossfaderCurve(CrossfaderCurve::ScratchCut),
    );

    let outcome = state.reopen_audio(&Settings::default());

    assert_eq!(state.crossfader_curve(), CrossfaderCurve::ScratchCut);

    // The trace of the session names the curve, so the tests and the
    // diagnostics see that the new engine got it.
    assert!(
        state
            .dispatched()
            .iter()
            .any(|command| matches!(command, EngineCommand::SetCrossfaderCurve { curve: 2 })),
        "the reopening has to send the curve to the new engine"
    );

    if let Some(engine) = state.engine() {
        assert_eq!(engine.crossfader_curve(), CrossfaderCurve::ScratchCut);
    } else {
        assert!(!outcome.engine_ready);
    }
}

#[test]
fn the_curve_of_the_settings_is_translated_into_the_curve_of_the_engine() {
    for curve in CrossfaderCurve::ALL {
        assert_eq!(engine_curve(config_curve(curve)), curve);
    }
}
