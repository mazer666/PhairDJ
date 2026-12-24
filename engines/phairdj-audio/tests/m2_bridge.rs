// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! m2_bridge.rs — Integration tests of the M2 mixer chain against the real
//! native library (`libphairdj_audio`).
//!
//! The tests drive the public `phairdj_audio::Engine` API and therefore
//! exercise the whole path: Rust facade → `extern "C"` binding → C++ engine.
//! No mock and no stub is involved; the shared library is linked dynamically
//! by `build.rs`.
//!
//! The engine is created with the default configuration.  On a machine without
//! an audio device the native engine still starts (the output backend is
//! skipped) and the control path stays fully functional, so these tests also
//! run in a headless sandbox.

use phairdj_audio::{
    list_output_devices, BridgeError, Engine, EngineConfig, EqBand, MAX_RENDER_FRAMES,
};

/// Create an engine for the tests.
fn engine() -> Engine {
    Engine::new(EngineConfig::default()).expect("engine creation must succeed")
}

#[test]
fn engine_creation_reports_a_live_handle() {
    let engine = engine();
    // The output stream needs an audio device; the engine itself does not.
    // Either way the handle must be usable.
    let _ = engine.is_running();
    assert!(!engine.is_loaded(0));
    assert!(!engine.is_loaded(1));
}

#[test]
fn equaliser_accepts_all_three_bands() {
    let engine = engine();
    for band in EqBand::ALL {
        assert!(engine.set_eq(0, band, 1.0).is_ok());
        assert!(engine.set_eq_db(0, band, 0.0).is_ok());
        assert!(engine.set_eq_kill(0, band, true).is_ok());
        assert!(engine.set_eq_kill(0, band, false).is_ok());
    }
    // An invalid deck index is refused before the call reaches the engine.
    assert!(matches!(
        engine.set_eq(7, EqBand::Low, 1.0),
        Err(BridgeError::InvalidArg)
    ));
}

#[test]
fn equaliser_kill_is_idempotent() {
    let engine = engine();
    assert!(engine.set_eq_kill(1, EqBand::Mid, true).is_ok());
    assert!(engine.set_eq_kill(1, EqBand::Mid, true).is_ok());
    assert!(engine.set_eq_kill(1, EqBand::Mid, false).is_ok());
}

#[test]
fn filter_and_resonance_are_accepted() {
    let engine = engine();
    assert!(engine.set_filter(0, 0.0).is_ok());
    assert!(engine.set_filter(0, -0.5).is_ok());
    assert!(engine.set_filter(0, 0.75).is_ok());
    assert!(engine.set_filter_resonance(0, 1.0).is_ok());
    assert!(engine.set_filter_resonance(1, 10.0).is_ok());
    assert!(matches!(
        engine.set_filter(9, 0.0),
        Err(BridgeError::InvalidArg)
    ));
}

// ---------------------------------------------------------------------------
// Channel trim
// ---------------------------------------------------------------------------

#[test]
fn channel_trim_is_accepted_and_read_back() {
    let engine = engine();
    assert_eq!(engine.trim(0), 1.0);
    assert_eq!(engine.trim(1), 1.0);
    assert!(engine.set_trim(0, 1.5).is_ok());
    assert_eq!(engine.trim(0), 1.5);
    assert!(engine.set_trim(1, 0.5).is_ok());
    assert_eq!(engine.trim(1), 0.5);
    assert_eq!(engine.trim(0), 1.5);
}

#[test]
fn channel_trim_values_outside_the_range_are_clamped() {
    let engine = engine();
    // Values outside the accepted range are clamped, not refused.
    assert!(engine.set_trim(0, 10.0).is_ok());
    assert_eq!(engine.trim(0), 2.0);
    assert!(engine.set_trim(0, -1.0).is_ok());
    assert_eq!(engine.trim(0), 0.25);
    assert!(engine.set_trim(0, 0.01).is_ok());
    assert_eq!(engine.trim(0), 0.25);
}

#[test]
fn channel_trim_refuses_an_invalid_deck_index() {
    let engine = engine();
    assert!(matches!(
        engine.set_trim(7, 1.0),
        Err(BridgeError::InvalidArg)
    ));
    // An invalid deck reports the neutral trim.
    assert_eq!(engine.trim(7), 1.0);
}

#[test]
fn the_channel_trim_does_not_disturb_the_master_output() {
    let engine = engine();
    assert!(engine.set_trim(0, 2.0).is_ok());
    // The render runs the same chain as the realtime callback.
    let block = engine.render_block(256).expect("render must succeed");
    assert_eq!(block.len(), 512);
    assert!(block.iter().all(|sample| sample.is_finite()));
}

// ---------------------------------------------------------------------------
// Smoothing
// ---------------------------------------------------------------------------

#[test]
fn smoothing_time_is_accepted() {
    let engine = engine();
    assert!(engine.set_smoothing_ms(10.0).is_ok());
    assert!(engine.set_smoothing_ms(0.1).is_ok());
    assert!(engine.set_smoothing_ms(100.0).is_ok());
}

#[test]
fn panic_mute_can_be_engaged_and_released() {
    let engine = engine();
    assert!(!engine.is_panic_muted());
    engine.set_panic_mute(true);
    assert!(engine.is_panic_muted());
    engine.set_panic_mute(false);
    assert!(!engine.is_panic_muted());
}

#[test]
fn level_meters_report_the_real_engine_values() {
    let engine = engine();
    let deck_levels = engine.deck_levels(0).expect("deck levels must be readable");
    assert!(deck_levels.left >= 0.0);
    assert!(deck_levels.right >= 0.0);
    assert!(deck_levels.left.is_finite());
    assert!(deck_levels.right.is_finite());

    let master_levels = engine
        .master_levels()
        .expect("master levels must be readable");
    assert!(master_levels.left >= 0.0);
    assert!(master_levels.right >= 0.0);
    assert!(master_levels.left.is_finite());
    assert!(master_levels.right.is_finite());

    assert!(matches!(
        engine.deck_levels(4),
        Err(BridgeError::InvalidArg)
    ));
}

#[test]
fn panic_mute_silences_the_master_output() {
    let engine = engine();
    let before = engine.render_block(256).expect("render must succeed");
    assert_eq!(before.len(), 512);

    engine.set_panic_mute(true);
    let muted = engine.render_block(256).expect("render must succeed");
    assert_eq!(muted.len(), 512);
    assert!(
        muted.iter().all(|sample| *sample == 0.0),
        "the panic mute must zero the master output"
    );

    engine.set_panic_mute(false);
}

#[test]
fn cue_points_are_stored_cleared_and_jumped_to() {
    let engine = engine();
    // A slot without a cue point cannot be jumped to.
    assert!(matches!(
        engine.jump_to_cue(0, 3),
        Err(BridgeError::NotReady)
    ));

    assert!(engine.set_cue(0, 3, 44_100).is_ok());
    assert!(engine.jump_to_cue(0, 3).is_ok());
    assert!(engine.clear_cue(0, 3).is_ok());
    assert!(matches!(
        engine.jump_to_cue(0, 3),
        Err(BridgeError::NotReady)
    ));

    // An invalid slot index is refused.
    assert!(matches!(
        engine.set_cue(0, 8, 0),
        Err(BridgeError::InvalidArg)
    ));
    assert!(matches!(
        engine.clear_cue(0, 8),
        Err(BridgeError::InvalidArg)
    ));
    assert!(matches!(
        engine.jump_to_cue(0, 8),
        Err(BridgeError::InvalidArg)
    ));
}

#[test]
fn loop_region_is_accepted_and_cleared() {
    let engine = engine();
    assert!(engine.set_loop(0, 0, 44_100, true).is_ok());
    assert!(engine.clear_loop(0).is_ok());

    // A region whose end is not after its start is refused by the engine.
    assert!(matches!(
        engine.set_loop(0, 44_100, 44_100, true),
        Err(BridgeError::InvalidArg)
    ));
    assert!(matches!(
        engine.set_loop(0, 88_200, 44_100, true),
        Err(BridgeError::InvalidArg)
    ));
    assert!(matches!(engine.clear_loop(5), Err(BridgeError::InvalidArg)));
}

#[test]
fn underrun_counter_starts_at_zero() {
    let engine = engine();
    assert_eq!(engine.underrun_count(), 0);
}

// ---------------------------------------------------------------------------
// DJ effects: stereo echo and reverb
// ---------------------------------------------------------------------------

#[test]
fn echo_parameters_are_accepted() {
    let engine = engine();
    assert!(engine.set_fx_echo(0, 0.0, 0.0, 20.0).is_ok());
    assert!(engine.set_fx_echo(0, 0.5, 0.35, 250.0).is_ok());
    assert!(engine.set_fx_echo(1, 1.0, 0.9, 1500.0).is_ok());

    // An invalid deck index is refused before the call reaches the engine.
    assert!(matches!(
        engine.set_fx_echo(7, 0.5, 0.35, 250.0),
        Err(BridgeError::InvalidArg)
    ));
}

#[test]
fn echo_parameters_outside_the_range_are_clamped() {
    let engine = engine();
    // Values outside the accepted range are clamped, not refused.
    assert!(engine.set_fx_echo(0, 2.0, 1.5, 5000.0).is_ok());
    assert!(engine.set_fx_echo(0, -1.0, -0.5, 1.0).is_ok());
    // The engine stays usable after the clamped values.
    assert!(engine.set_fx_echo(0, 0.5, 0.35, 250.0).is_ok());
}

#[test]
fn reverb_parameters_are_accepted() {
    let engine = engine();
    assert!(engine.set_fx_reverb(0, 0.0, 0.0).is_ok());
    assert!(engine.set_fx_reverb(0, 0.5, 0.6).is_ok());
    assert!(engine.set_fx_reverb(1, 1.0, 0.95).is_ok());

    // An invalid deck index is refused before the call reaches the engine.
    assert!(matches!(
        engine.set_fx_reverb(7, 0.5, 0.6),
        Err(BridgeError::InvalidArg)
    ));
}

#[test]
fn reverb_parameters_outside_the_range_are_clamped() {
    let engine = engine();
    assert!(engine.set_fx_reverb(0, 2.0, 1.5).is_ok());
    assert!(engine.set_fx_reverb(0, -1.0, -0.5).is_ok());
    assert!(engine.set_fx_reverb(0, 0.5, 0.6).is_ok());
}

#[test]
fn the_effects_do_not_disturb_the_master_output() {
    let engine = engine();
    assert!(engine.set_fx_echo(0, 1.0, 0.9, 250.0).is_ok());
    assert!(engine.set_fx_reverb(0, 1.0, 0.95).is_ok());

    // The render runs the same chain as the realtime callback, so the
    // effects are part of the master signal and must stay finite.
    let block = engine.render_block(256).expect("render must succeed");
    assert_eq!(block.len(), 512);
    assert!(block.iter().all(|sample| sample.is_finite()));
}

// ---------------------------------------------------------------------------
// Cue bus (AUDIO-009)
// ---------------------------------------------------------------------------

#[test]
fn cue_source_is_selected_and_deselected_per_deck() {
    let engine = engine();
    assert!(!engine.is_deck_cue(0));
    assert!(!engine.is_deck_cue(1));

    assert!(engine.set_deck_cue(0, true).is_ok());
    assert!(engine.is_deck_cue(0));
    assert!(!engine.is_deck_cue(1));

    assert!(engine.set_deck_cue(1, true).is_ok());
    assert!(engine.is_deck_cue(1));

    assert!(engine.set_deck_cue(0, false).is_ok());
    assert!(!engine.is_deck_cue(0));
    assert!(engine.is_deck_cue(1));

    // An invalid deck index is refused before the call reaches the engine.
    assert!(matches!(
        engine.set_deck_cue(7, true),
        Err(BridgeError::InvalidArg)
    ));
    assert!(!engine.is_deck_cue(7));
}

#[test]
fn cue_mix_and_cue_gain_are_accepted() {
    let engine = engine();
    engine.set_cue_mix(0.0);
    engine.set_cue_mix(0.5);
    engine.set_cue_mix(1.0);
    // Values outside the accepted range are clamped, not refused.
    engine.set_cue_mix(-1.0);
    engine.set_cue_mix(2.0);

    engine.set_cue_gain(0.0);
    engine.set_cue_gain(0.8);
    engine.set_cue_gain(1.0);
    engine.set_cue_gain(-1.0);
    engine.set_cue_gain(4.0);
}

#[test]
fn render_cue_block_produces_the_requested_number_of_frames() {
    let engine = engine();
    let frames = 128u32;
    let block = engine
        .render_cue_block(frames)
        .expect("cue render must succeed");
    assert_eq!(block.len(), frames as usize * 2);
    assert!(block.iter().all(|sample| sample.is_finite()));

    // A block that is too large is refused.
    assert!(matches!(
        engine.render_cue_block(MAX_RENDER_FRAMES + 1),
        Err(BridgeError::InvalidArg)
    ));
    assert!(matches!(
        engine.render_cue_block(0),
        Err(BridgeError::InvalidArg)
    ));

    // The largest accepted block still renders.
    let largest = engine
        .render_cue_block(MAX_RENDER_FRAMES)
        .expect("the largest cue block must render");
    assert_eq!(largest.len(), MAX_RENDER_FRAMES as usize * 2);
}

#[test]
fn render_cue_block_into_uses_the_caller_buffer() {
    let engine = engine();
    let mut buffer = [7.0f32; 16];
    engine
        .render_cue_block_into(&mut buffer, 4)
        .expect("cue render into a caller buffer must succeed");
    assert!(buffer[0..8].iter().all(|sample| sample.is_finite()));
    assert!(buffer[8..16].iter().all(|sample| *sample == 7.0));

    // A buffer that is too small is refused.
    let mut too_small = [0.0f32; 4];
    assert!(matches!(
        engine.render_cue_block_into(&mut too_small, 4),
        Err(BridgeError::InvalidArg)
    ));
}

#[test]
fn render_block_produces_the_requested_number_of_frames() {
    let engine = engine();
    let frames = 128u32;
    let block = engine.render_block(frames).expect("render must succeed");
    assert_eq!(block.len(), frames as usize * 2);
    assert!(block.iter().all(|sample| sample.is_finite()));

    // A block that is too large is refused.
    assert!(matches!(
        engine.render_block(MAX_RENDER_FRAMES + 1),
        Err(BridgeError::InvalidArg)
    ));
    assert!(matches!(
        engine.render_block(0),
        Err(BridgeError::InvalidArg)
    ));

    // The largest accepted block still renders.
    let largest = engine
        .render_block(MAX_RENDER_FRAMES)
        .expect("the largest block must render");
    assert_eq!(largest.len(), MAX_RENDER_FRAMES as usize * 2);
}

#[test]
fn render_block_into_uses_the_caller_buffer() {
    let engine = engine();
    // Eight samples are written (four interleaved frames); the tail of the
    // buffer must stay untouched.
    let mut buffer = [7.0f32; 16];
    engine
        .render_block_into(&mut buffer, 4)
        .expect("render into a caller buffer must succeed");
    assert!(buffer[0..8].iter().all(|sample| sample.is_finite()));
    assert!(buffer[8..16].iter().all(|sample| *sample == 7.0));

    // A buffer that is too small is refused.
    let mut too_small = [0.0f32; 4];
    assert!(matches!(
        engine.render_block_into(&mut too_small, 4),
        Err(BridgeError::InvalidArg)
    ));
}

// ---------------------------------------------------------------------------
// Key lock / master tempo  (DECK-006)
// ---------------------------------------------------------------------------

#[test]
fn key_lock_is_released_by_default() {
    let engine = engine();
    assert!(!engine.is_key_lock(0));
    assert!(!engine.is_key_lock(1));
}

#[test]
fn key_lock_can_be_engaged_and_released() {
    let engine = engine();
    assert!(engine.set_key_lock(0, true).is_ok());
    assert!(engine.is_key_lock(0));
    assert!(engine.set_key_lock(0, false).is_ok());
    assert!(!engine.is_key_lock(0));

    // The two decks are independent.
    assert!(engine.set_key_lock(1, true).is_ok());
    assert!(engine.is_key_lock(1));
    assert!(!engine.is_key_lock(0));
}

#[test]
fn key_lock_refuses_an_invalid_deck_index() {
    let engine = engine();
    assert!(matches!(
        engine.set_key_lock(7, true),
        Err(BridgeError::InvalidArg)
    ));
    // An invalid deck never reports a locked key lock.
    assert!(!engine.is_key_lock(7));
}

// ---------------------------------------------------------------------------
// Output devices
// ---------------------------------------------------------------------------

#[test]
fn output_device_enumeration_answers_with_device_names() {
    let devices = list_output_devices();

    // Every reported device has a name; the list may be empty on a machine
    // without an audio backend.
    for device in &devices {
        assert!(!device.is_empty(), "a reported device must have a name");
    }

    // The enumeration is stable within one call — the same call must not
    // report a device twice.
    let mut unique = devices.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), devices.len());
}

#[test]
fn an_engine_can_be_created_for_the_default_device() {
    // Without a device name the engine is created even without an audio
    // device; the output stream may then stay closed.
    let engine = Engine::with_output_device(EngineConfig::default(), None)
        .expect("an engine without a device name must be created");
    let _ = engine.is_running();
    assert!(!engine.is_loaded(0));
}

#[test]
fn an_unknown_output_device_is_refused() {
    // A device that does not exist must not produce an engine.
    let result = Engine::with_output_device(EngineConfig::default(), Some("__nonexistent__"));
    assert!(matches!(result, Err(BridgeError::DeviceNotFound)));
}

#[test]
fn a_known_output_device_can_be_selected() {
    let devices = list_output_devices();
    let Some(device) = devices.first() else {
        // No output device on this machine — nothing to select.
        return;
    };

    match Engine::with_output_device(EngineConfig::default(), Some(device)) {
        Ok(engine) => {
            // The engine plays through the selected device; the stream may
            // stay closed when the device cannot be opened.
            let _ = engine.is_running();
        }
        Err(BridgeError::CreateFailed) => {
            // The device exists but could not be opened — for example because
            // another application holds it.  The device was found, so this is
            // not a "device not found" error.
        }
        Err(other) => panic!("unexpected error for an existing device: {other}"),
    }
}

// ---------------------------------------------------------------------------
// Headphone cue bus: the second output stream (AUDIO-009)
// ---------------------------------------------------------------------------

#[test]
fn an_engine_can_be_created_without_a_cue_device() {
    let engine = Engine::with_devices(EngineConfig::default(), None, None)
        .expect("an engine without a cue device must be created");
    // Without a cue device the cue bus stays in the main output.
    assert!(!engine.has_cue_output());
    assert!(!engine.is_loaded(0));
}

#[test]
fn an_unknown_cue_device_is_refused() {
    let result = Engine::with_devices(EngineConfig::default(), None, Some("__nonexistent_cue__"));
    assert!(matches!(result, Err(BridgeError::DeviceNotFound)));
}

#[test]
fn the_cue_device_may_be_the_same_as_the_output_device() {
    let devices = list_output_devices();
    let Some(device) = devices.first() else {
        // No output device on this machine — nothing to select.
        return;
    };

    match Engine::with_devices(EngineConfig::default(), Some(device), Some(device)) {
        Ok(engine) => {
            // One device plays one stream; the cue bus stays in the main
            // output and no second stream is opened.
            assert!(!engine.has_cue_output());
        }
        Err(BridgeError::CreateFailed) => {
            // The device exists but could not be opened — for example because
            // another application holds it.
        }
        Err(other) => panic!("unexpected error for an existing device: {other}"),
    }
}

#[test]
fn a_known_cue_device_is_handled_without_crashing() {
    let devices = list_output_devices();
    let Some(device) = devices.first() else {
        // No output device on this machine — nothing to select.
        return;
    };

    match Engine::with_devices(EngineConfig::default(), None, Some(device)) {
        Ok(engine) => {
            // The engine stays usable whatever the outcome of the second
            // stream: the cue bus may be the device of the main output.
            let _ = engine.has_cue_output();
            let _ = engine.is_running();
        }
        Err(BridgeError::CreateFailed) => {
            // The cue device exists but could not be opened as a second
            // stream — for example because the main output already holds it.
        }
        Err(other) => panic!("unexpected error for an existing cue device: {other}"),
    }
}
