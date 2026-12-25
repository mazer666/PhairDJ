// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the live reopening of the audio streams.
//!
//! They cover the three promises of the reopening:
//!
//!   * the session of the user survives it: the mixer and the decks keep
//!     their state, and the commands of the session tell what was sent to
//!     the new engine;
//!   * the streams run with the configuration of the settings: the sample
//!     rate, the buffer size and the devices are the new ones;
//!   * saving the settings applies the change: the streams are opened
//!     again and the deck that was loaded stays loaded.
//!
//! The tests never open an audio file: a machine without an audio device
//! is a normal machine for them.  The commands of the session are only
//! checked when the engine runs.

use std::path::PathBuf;

use phairdj_core::config::Settings;

use super::*;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The settings of a session that runs at the default rate.
fn settings() -> Settings {
    Settings::default()
}

/// The settings of a session that runs at another rate and buffer size.
fn other_settings() -> Settings {
    let mut settings = Settings::default();

    settings.audio.sample_rate = 48_000;
    settings.audio.buffer_size = 256;

    settings
}

/// A studio with the real engine.
///
/// The studio is built with the engine of the machine: on a machine
/// without an audio device the engine exists, but it does not play.
fn studio() -> DjState {
    DjState::new()
}

/// Give a deck the state of a session that was played.
///
/// The file does not exist: the tests are about the state of the
/// interface, not about the decoding of a file.
fn fill_deck(state: &mut DjState, deck: u32) {
    let slot = &mut state.decks[deck as usize];

    slot.path = Some(PathBuf::from("/music/reopen-test.flac"));
    slot.title = "Reopen Test".to_string();
    slot.artist = "Artist".to_string();
    slot.bpm = 124.0;
    slot.total_frames = 44_100 * 180;
    slot.position_frames = 44_100 * 30;
    slot.fader = 0.4;
    slot.eq_low = 1.5;
    slot.eq_mid = 0.5;
    slot.eq_high = 1.25;
    slot.eq_kill = [true, false, false];
    slot.filter = -0.5;
    slot.tempo_ratio = 1.08;
    slot.key_lock = true;
    slot.echo_wet = 0.4;
    slot.echo_feedback = 0.5;
    slot.reverb_wet = 0.3;
    slot.reverb_decay = 0.7;
    slot.flanger_wet = 0.2;
    slot.flanger_rate_hz = 1.5;
    slot.flanger_depth = 0.6;
    slot.flanger_feedback = 0.4;
    slot.phaser_wet = 0.15;
    slot.phaser_rate_hz = 0.8;
    slot.phaser_depth = 0.7;
    slot.phaser_feedback = 0.5;
    slot.cue_frame = Some(44_100 * 10);
    slot.hot_cues = [
        Some(44_100 * 5),
        None,
        Some(44_100 * 20),
        None,
        None,
        None,
        None,
        None,
    ];
    slot.loop_enabled = true;
    slot.loop_beats = 4;
    slot.cue_enabled = true;
    slot.playing = true;
}

/// The commands of a studio, in the order they were dispatched.
fn commands(state: &DjState) -> Vec<EngineCommand> {
    state.dispatched().to_vec()
}

/// True when the trace holds a command of the given kind.
fn holds(trace: &[EngineCommand], wanted: &EngineCommand) -> bool {
    trace.iter().any(|command| command == wanted)
}

// ---------------------------------------------------------------------------
// The state of the session
// ---------------------------------------------------------------------------

#[test]
fn the_reopening_keeps_the_state_of_the_mixer() {
    let mut state = studio();

    state.set_crossfader(0.25);
    state.set_master_gain(0.7);
    state.set_cue_mix(0.3);
    state.set_cue_gain(1.1);
    state.toggle_panic_mute();

    let outcome = state.reopen_audio(&settings());

    assert!(outcome.error.is_none());

    let mixer = state.mixer();
    assert_eq!(mixer.crossfader, 0.25);
    assert_eq!(mixer.master_gain, 0.7);
    assert_eq!(mixer.cue_mix, 0.3);
    assert_eq!(mixer.cue_gain, 1.1);
    assert!(mixer.panic_mute);
}

#[test]
fn the_reopening_keeps_the_state_of_the_decks() {
    let mut state = studio();

    fill_deck(&mut state, DECK_A);

    let outcome = state.reopen_audio(&settings());

    assert!(outcome.error.is_none());

    let deck = state.deck(DECK_A);
    assert_eq!(deck.fader, 0.4);
    assert_eq!(deck.eq_low, 1.5);
    assert_eq!(deck.eq_mid, 0.5);
    assert_eq!(deck.eq_high, 1.25);
    assert_eq!(deck.eq_kill, [true, false, false]);
    assert_eq!(deck.filter, -0.5);
    assert_eq!(deck.tempo_ratio, 1.08);
    assert!(deck.key_lock);
    assert_eq!(deck.echo_wet, 0.4);
    assert_eq!(deck.echo_feedback, 0.5);
    assert_eq!(deck.reverb_wet, 0.3);
    assert_eq!(deck.reverb_decay, 0.7);
    assert_eq!(deck.cue_frame, Some(44_100 * 10));
    assert_eq!(deck.hot_cues[0], Some(44_100 * 5));
    assert_eq!(deck.hot_cues[2], Some(44_100 * 20));
    assert!(deck.loop_enabled);
    assert_eq!(deck.loop_beats, 4);
    assert!(deck.cue_enabled);
    assert!(deck.playing);
    // The file of the deck stays on the deck: the reopening loads it
    // again, it does not unload it.
    assert!(deck.is_loaded());
}

#[test]
fn the_reopening_sends_the_state_of_the_session_to_the_new_engine() {
    let mut state = studio();

    fill_deck(&mut state, DECK_A);

    state.set_crossfader(0.25);
    state.set_master_gain(0.7);
    state.set_cue_mix(0.3);
    state.set_cue_gain(1.1);
    state.toggle_panic_mute();

    // The trace starts at the reopening, so every command below was sent
    // to the new engine.
    state.dispatched.clear();

    let _ = state.reopen_audio(&settings());

    let trace = commands(&state);

    // The reopening itself is part of the trace.
    assert!(holds(
        &trace,
        &EngineCommand::ReopenAudio {
            sample_rate: 44_100,
            buffer_size: 128,
            output_device: None,
            cue_device: None,
        }
    ));

    if !state.is_ready() {
        // Without an engine nothing was sent to it; the state of the
        // interface is the only thing the test can read.
        return;
    }

    assert!(holds(&trace, &EngineCommand::SetCrossfader { value: 0.25 }));
    assert!(holds(&trace, &EngineCommand::SetMasterGain { value: 0.7 }));
    assert!(holds(&trace, &EngineCommand::SetCueMix { value: 0.3 }));
    assert!(holds(&trace, &EngineCommand::SetCueGain { value: 1.1 }));
    assert!(holds(&trace, &EngineCommand::SetPanicMute { muted: true }));
    assert!(holds(
        &trace,
        &EngineCommand::SetFader {
            deck: DECK_A,
            value: 0.4
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetEq {
            deck: DECK_A,
            band: 0,
            gain: 1.5
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetEqKill {
            deck: DECK_A,
            band: 0,
            kill: true
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetFilter {
            deck: DECK_A,
            value: -0.5
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetTempoRatio {
            deck: DECK_A,
            ratio: 1.08
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetKeyLock {
            deck: DECK_A,
            enabled: true
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetCue {
            deck: DECK_A,
            slot: 0,
            frame: 44_100 * 5,
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetDeckCue {
            deck: DECK_A,
            enabled: true
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetFxFlanger {
            deck: DECK_A,
            wet: 0.2,
            rate_hz: 1.5,
            depth: 0.6,
            feedback: 0.4,
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetFxPhaser {
            deck: DECK_A,
            wet: 0.15,
            rate_hz: 0.8,
            depth: 0.7,
            feedback: 0.5,
        }
    ));
    assert!(holds(&trace, &EngineCommand::Play { deck: DECK_A }));
}

// ---------------------------------------------------------------------------
// The configuration of the streams
// ---------------------------------------------------------------------------

#[test]
fn the_reopening_takes_the_configuration_of_the_settings() {
    let mut state = studio();

    let outcome = state.reopen_audio(&other_settings());

    assert!(outcome.error.is_none());
    assert_eq!(state.sample_rate(), 48_000);
    assert_eq!(state.buffer_size(), 256);
    assert_eq!(state.output_device(), None);
    assert_eq!(state.cue_device(), None);
    assert_eq!(state.active_cue_device(), None);
    assert!(!state.has_cue_output());
}

#[test]
fn the_reopening_names_the_devices_of_the_settings() {
    let mut state = studio();

    let mut settings = settings();
    settings.audio.output_device = "Not A Device".to_string();
    settings.audio.cue_device = "Not A Cue".to_string();

    let _ = state.reopen_audio(&settings);

    // The devices of the settings are named, the ones that are really
    // open are the ones the engine could open.
    assert_eq!(state.cue_device(), Some("Not A Cue"));
    assert!(state
        .warnings()
        .iter()
        .any(|warning| warning.contains("Not A Device")));
}

#[test]
fn a_position_is_carried_over_into_the_new_sample_rate() {
    let mut state = studio();

    // The deck plays in the middle of a minute of the track.
    state.decks[DECK_A as usize].position_frames = 44_100 * 30;

    let _ = state.reopen_audio(&other_settings());

    // The same moment of the track, counted in the frames of the new
    // sample rate.
    assert_eq!(state.deck(DECK_A).position_frames, 48_000 * 30);
}

// ---------------------------------------------------------------------------
// The save of the settings
// ---------------------------------------------------------------------------

#[test]
fn saving_changed_audio_settings_opens_the_streams_again() {
    let directory = tempfile::tempdir().unwrap();
    let paths = crate::app::BootstrapPaths {
        settings_file: directory.path().join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.path().join("data").join("library.db"),
        cache_root: directory.path().join("cache"),
    };

    let mut state = crate::app::bootstrap_with(&paths);

    // The deck holds a track before the settings are written.
    let _ = crate::dj::update(
        &mut state.dj,
        DjMessage::LoadTrack {
            deck: DECK_A,
            track: LoadedTrack {
                path: PathBuf::from("/music/reopen-test.flac"),
                title: "Reopen Test".to_string(),
                artist: "Artist".to_string(),
                bpm: Some(124.0),
                key: None,
                track_id: None,
                content_hash: None,
                loudness: LoudnessMeasurement::none(),
            },
        },
    );

    assert!(state.dj.deck(DECK_A).is_loaded());

    let mut changed = state.settings.clone();
    changed.audio.sample_rate = 48_000;
    changed.audio.buffer_size = 256;

    let sequence = crate::app::settings_writer::request(
        changed.clone(),
        state.settings_path.clone(),
    )
    .sequence();

    let _ = crate::app::update(
        &mut state,
        crate::app::Message::SettingsSaved(Ok(Box::new(crate::app::SavedSettings::new(
            sequence, changed,
        )))),
    );

    // The streams run with the new configuration.
    assert_eq!(state.dj.sample_rate(), 48_000);
    assert_eq!(state.dj.buffer_size(), 256);

    // The deck keeps its track.
    assert!(state.dj.deck(DECK_A).is_loaded());
    assert_eq!(state.dj.deck(DECK_A).title, "Reopen Test");

    // The user is told that the change was applied live.
    let notice = state.settings_notice.clone().unwrap_or_default();
    assert!(notice.contains("Applied live on Save"), "notice: {notice}");

    // The trace holds the reopening.
    assert!(commands(&state.dj).iter().any(|command| matches!(
        command,
        EngineCommand::ReopenAudio {
            sample_rate: 48_000,
            buffer_size: 256,
            ..
        }
    )));
}

#[test]
fn saving_unchanged_audio_settings_leaves_the_streams_alone() {
    let directory = tempfile::tempdir().unwrap();
    let paths = crate::app::BootstrapPaths {
        settings_file: directory.path().join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.path().join("data").join("library.db"),
        cache_root: directory.path().join("cache"),
    };

    let mut state = crate::app::bootstrap_with(&paths);

    let unchanged = state.settings.clone();

    let sequence = crate::app::settings_writer::request(
        unchanged.clone(),
        state.settings_path.clone(),
    )
    .sequence();

    let _ = crate::app::update(
        &mut state,
        crate::app::Message::SettingsSaved(Ok(Box::new(crate::app::SavedSettings::new(
            sequence, unchanged,
        )))),
    );

    assert!(!commands(&state.dj)
        .iter()
        .any(|command| matches!(command, EngineCommand::ReopenAudio { .. })));
}
