// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/sampler_tests.rs — the tests of the performance sampler.
//!
//! The tests cover what the DJ does with the four pads: a file is
//! loaded into a pad, the pad is triggered and stopped, the loop is
//! switched, the gain is held in its range and the choke group gives
//! way to the pad the user triggered.
//!
//! The tests also cover the reopening of the audio streams: the pads
//! that held a sample before hold it afterwards.
//!
//! The samples of the tests are written into a temporary folder as WAV
//! files, so that the engine really decodes them.

use std::path::{Path, PathBuf};

use phairdj_core::config::Settings;

use super::sampler::{self, SampleRequest, DEFAULT_SAMPLE_GAIN};
use super::*;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Write a short sample into a folder.
///
/// The file is a WAV file with a short sine tone: the engine decodes it
/// like every other file of the library.
fn write_sample(directory: &Path, name: &str) -> PathBuf {
    let path = directory.join(name);
    let rate: u32 = 44_100;
    let frames: u32 = 4_410;
    let mut samples: Vec<i16> = Vec::with_capacity(frames as usize);

    for frame in 0..frames {
        let phase = frame as f32 / rate as f32 * 440.0 * std::f32::consts::TAU;
        samples.push((phase.sin() * 12_000.0) as i16);
    }

    let data_bytes = (samples.len() * 2) as u32;
    let mut bytes: Vec<u8> = Vec::with_capacity(44 + data_bytes as usize);

    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());

    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }

    std::fs::write(&path, bytes).expect("the sample is written");
    path
}

/// The commands of the studio, in the order they were dispatched.
fn commands(state: &DjState) -> Vec<EngineCommand> {
    state.dispatched().to_vec()
}

/// True when the trace holds a command of the given kind.
fn holds(trace: &[EngineCommand], wanted: &EngineCommand) -> bool {
    trace.iter().any(|command| command == wanted)
}

/// Load a sample into a pad of the engine of the studio.
///
/// The load of the studio runs on a worker thread; the tests call the
/// worker directly, so that the engine really holds the sample before
/// the pad is triggered.
fn load_into_studio(state: &mut DjState, slot: u8, path: &Path) {
    // The interface shows the file of the pad…
    let _ = update(
        state,
        DjMessage::LoadSample {
            slot,
            path: path.to_path_buf(),
        },
    );

    // … and the engine really holds the sample.
    let request = SampleRequest {
        slot,
        path: path.to_path_buf(),
        restored: false,
    };

    let engine = state.engine().expect("the studio has an engine").clone();

    let result = sampler::load_into_engine(&engine, &request);
    sampler::apply_sample_loaded(state, request, result);
}

// ---------------------------------------------------------------------------
// The pads hold their samples
// ---------------------------------------------------------------------------

#[test]
fn a_sample_is_loaded_into_a_pad() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = write_sample(directory.path(), "kick.wav");
    let mut state = DjState::without_engine();

    let _ = update(
        &mut state,
        DjMessage::LoadSample {
            slot: 1,
            path: path.clone(),
        },
    );

    let pad = &state.sampler().pads[1];
    assert_eq!(pad.path.as_deref(), Some(path.as_path()));
    assert_eq!(pad.name.as_deref(), Some("kick"));
    assert!(!pad.playing);
}

#[test]
fn the_gain_of_a_fresh_pad_is_unity() {
    let state = DjState::without_engine();

    assert_eq!(state.sampler().pads[0].gain, DEFAULT_SAMPLE_GAIN);
    assert!(!state.sampler().pads[0].loop_enabled);
    assert!(!state.sampler().pads[0].choke_enabled);
    assert!(state.sampler().pads[0].path.is_none());
}

#[test]
fn the_loading_of_a_sample_reaches_the_engine() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = write_sample(directory.path(), "clap.wav");
    let mut state = DjState::new();

    load_into_studio(&mut state, 2, &path);

    assert!(holds(
        &commands(&state),
        &EngineCommand::LoadSample {
            slot: 2,
            path: path.clone(),
        }
    ));
}

#[test]
fn a_sample_that_cannot_be_loaded_leaves_the_pad_empty() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join("missing.wav");
    let mut state = DjState::new();

    let request = SampleRequest {
        slot: 0,
        path: path.clone(),
        restored: false,
    };

    // The pad shows the file the user asked for…
    let _ = update(
        &mut state,
        DjMessage::LoadSample {
            slot: 0,
            path: path.clone(),
        },
    );
    assert_eq!(
        state.sampler().pads[0].path.as_deref(),
        Some(path.as_path())
    );

    // … and the pad is empty again when the engine refuses the file.
    let engine = state.engine().expect("the studio has an engine").clone();
    let result = sampler::load_into_engine(&engine, &request);
    assert!(result.is_err());

    sampler::apply_sample_loaded(&mut state, request, result);

    assert!(state.sampler().pads[0].path.is_none());
    assert!(state.sampler().pads[0].name.is_none());
    assert!(state
        .errors()
        .iter()
        .any(|error| error.contains("could not be loaded")));
}

// ---------------------------------------------------------------------------
// The pads play
// ---------------------------------------------------------------------------

#[test]
fn a_pad_is_triggered_and_stopped() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = write_sample(directory.path(), "hat.wav");
    let mut state = DjState::new();

    load_into_studio(&mut state, 0, &path);

    let _ = update(&mut state, DjMessage::TriggerSample { slot: 0 });

    assert!(state.sampler().pads[0].playing);
    assert!(holds(
        &commands(&state),
        &EngineCommand::TriggerSample { slot: 0 }
    ));

    let _ = update(&mut state, DjMessage::StopSample { slot: 0 });

    assert!(!state.sampler().pads[0].playing);
    assert!(holds(
        &commands(&state),
        &EngineCommand::StopSample { slot: 0 }
    ));
}

#[test]
fn a_pad_without_a_sample_is_not_played() {
    let mut state = DjState::without_engine();

    let _ = update(&mut state, DjMessage::TriggerSample { slot: 0 });

    assert!(!state.sampler().pads[0].playing);
    assert!(state
        .errors()
        .iter()
        .any(|error| error.contains("no sample is loaded")));
}

// ---------------------------------------------------------------------------
// The pads of the choke group
// ---------------------------------------------------------------------------

#[test]
fn the_choke_group_stops_the_other_pad() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let first = write_sample(directory.path(), "one.wav");
    let second = write_sample(directory.path(), "two.wav");
    let mut state = DjState::new();

    load_into_studio(&mut state, 0, &first);
    load_into_studio(&mut state, 1, &second);

    // Both pads choke, so the second one takes the sample away from
    // the first one.
    let _ = update(&mut state, DjMessage::ToggleSampleChoke { slot: 0 });
    let _ = update(&mut state, DjMessage::ToggleSampleChoke { slot: 1 });

    let _ = update(&mut state, DjMessage::TriggerSample { slot: 0 });
    assert!(state.sampler().pads[0].playing);

    let _ = update(&mut state, DjMessage::TriggerSample { slot: 1 });

    assert!(!state.sampler().pads[0].playing);
    assert!(state.sampler().pads[1].playing);
    assert!(holds(
        &commands(&state),
        &EngineCommand::StopSample { slot: 0 }
    ));
}

#[test]
fn a_pad_that_does_not_choke_leaves_the_other_pad_alone() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let first = write_sample(directory.path(), "one.wav");
    let second = write_sample(directory.path(), "two.wav");
    let mut state = DjState::new();

    load_into_studio(&mut state, 0, &first);
    load_into_studio(&mut state, 1, &second);

    // Only the second pad chokes: the first one keeps its sample.
    let _ = update(&mut state, DjMessage::ToggleSampleChoke { slot: 1 });

    let _ = update(&mut state, DjMessage::TriggerSample { slot: 0 });
    let _ = update(&mut state, DjMessage::TriggerSample { slot: 1 });

    assert!(state.sampler().pads[0].playing);
    assert!(state.sampler().pads[1].playing);
    assert!(!holds(
        &commands(&state),
        &EngineCommand::StopSample { slot: 0 }
    ));
}

// ---------------------------------------------------------------------------
// The pads of the studio
// ---------------------------------------------------------------------------

#[test]
fn the_loop_of_a_pad_is_switched() {
    let mut state = DjState::new();

    let _ = update(&mut state, DjMessage::ToggleSampleLoop { slot: 2 });

    assert!(state.sampler().pads[2].loop_enabled);
    assert!(holds(
        &commands(&state),
        &EngineCommand::SetSampleLoop {
            slot: 2,
            enabled: true
        }
    ));

    let _ = update(&mut state, DjMessage::ToggleSampleLoop { slot: 2 });

    assert!(!state.sampler().pads[2].loop_enabled);
}

#[test]
fn the_gain_of_a_pad_is_held_in_its_range() {
    let mut state = DjState::new();

    let _ = update(&mut state, DjMessage::SetSampleGain { slot: 0, gain: 5.0 });

    assert_eq!(state.sampler().pads[0].gain, MAX_SAMPLE_GAIN);
    assert!(holds(
        &commands(&state),
        &EngineCommand::SetSampleGain {
            slot: 0,
            gain: MAX_SAMPLE_GAIN
        }
    ));

    let _ = update(
        &mut state,
        DjMessage::SetSampleGain {
            slot: 0,
            gain: -1.0,
        },
    );

    assert_eq!(state.sampler().pads[0].gain, MIN_SAMPLE_GAIN);
}

#[test]
fn the_tick_reads_the_pads_of_the_engine() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = write_sample(directory.path(), "loop.wav");
    let mut state = DjState::new();

    load_into_studio(&mut state, 0, &path);
    let _ = update(&mut state, DjMessage::TriggerSample { slot: 0 });
    assert!(state.sampler().pads[0].playing);

    // The engine knows whether the sample still sounds; the tick asks.
    let _ = update(&mut state, DjMessage::Tick);

    let engine = state.engine().expect("the studio has an engine");
    assert_eq!(state.sampler().pads[0].playing, engine.is_sample_playing(0));
}

// ---------------------------------------------------------------------------
// The reopening of the audio streams
// ---------------------------------------------------------------------------

#[test]
fn the_pads_are_loaded_again_when_the_streams_are_reopened() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = write_sample(directory.path(), "reopen.wav");
    let mut state = DjState::new();

    let _ = update(
        &mut state,
        DjMessage::LoadSample {
            slot: 1,
            path: path.clone(),
        },
    );
    let _ = update(&mut state, DjMessage::SetSampleGain { slot: 1, gain: 1.5 });
    let _ = update(&mut state, DjMessage::ToggleSampleLoop { slot: 1 });

    let outcome = state.reopen_audio(&Settings::default());
    assert!(outcome.engine_ready);

    let trace = commands(&state);

    assert!(holds(
        &trace,
        &EngineCommand::LoadSample {
            slot: 1,
            path: path.clone(),
        }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetSampleGain { slot: 1, gain: 1.5 }
    ));
    assert!(holds(
        &trace,
        &EngineCommand::SetSampleLoop {
            slot: 1,
            enabled: true
        }
    ));
}
