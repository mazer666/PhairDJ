// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/sampler_kit_tests.rs — the tests of the kit of the performance sampler.
//!
//! The tests cover the file of the user: a kit that is written is read
//! again, the file carries the permissions of a private file, a kit that
//! is damaged is reported instead of being guessed, and a pad whose file
//! is not on the disk any more does not take the other pads with it.
//!
//! The tests also cover the start of the application: the pads of the
//! user are restored, and the samples whose file is on the disk are
//! decoded in the background.
//!
//! The samples of the tests are written into a temporary folder as WAV
//! files, so that the engine really decodes them.

use std::path::{Path, PathBuf};

use super::sampler::DEFAULT_SAMPLE_GAIN;
use super::sampler_kit::{
    self, SamplerKit, SamplerKitPad, SAMPLER_KIT_FILE_NAME, SAMPLER_KIT_VERSION,
};
use super::*;
use crate::app::{bootstrap_with, BootstrapPaths};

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

/// A kit with the four pads of the studio.
fn kit_of(pads: Vec<SamplerKitPad>) -> SamplerKit {
    SamplerKit {
        version: SAMPLER_KIT_VERSION,
        pads,
    }
}

/// A pad of the kit that holds no file.
fn empty_pad() -> SamplerKitPad {
    SamplerKitPad::default()
}

/// The paths of a start-up in a temporary directory.
fn temp_paths(directory: &Path) -> BootstrapPaths {
    BootstrapPaths {
        settings_file: directory.join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.join("data").join("library.db"),
        cache_root: directory.join("cache"),
    }
}

// ---------------------------------------------------------------------------
// The file of the kit
// ---------------------------------------------------------------------------

#[test]
fn a_kit_is_written_and_read_again() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    let kit = kit_of(vec![
        SamplerKitPad {
            path: Some(PathBuf::from("/sounds/kick.wav")),
            gain: 0.5,
            loop_enabled: true,
            choke_enabled: false,
        },
        SamplerKitPad {
            path: Some(PathBuf::from("/sounds/clap.wav")),
            gain: 1.25,
            loop_enabled: false,
            choke_enabled: true,
        },
        empty_pad(),
        empty_pad(),
    ]);

    sampler_kit::save_kit(&path, &kit).expect("the kit is written");

    let read = sampler_kit::load_kit(&path)
        .expect("the kit is read")
        .expect("the kit is there");

    assert_eq!(read, kit);
}

#[test]
fn the_kit_file_is_a_private_file() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    let kit = kit_of(vec![empty_pad(); 4]);
    sampler_kit::save_kit(&path, &kit).expect("the kit is written");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mode = std::fs::metadata(&path)
            .expect("the kit is there")
            .permissions()
            .mode();

        assert_eq!(mode & 0o777, 0o600, "the kit is a private file");
    }
}

#[test]
fn the_kit_is_replaced_in_one_step() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    let kit = kit_of(vec![empty_pad(); 4]);
    sampler_kit::save_kit(&path, &kit).expect("the kit is written");

    // The temporary file of the write is renamed afterwards, so it is
    // not left behind.
    let temporary = directory
        .path()
        .join(format!("{SAMPLER_KIT_FILE_NAME}.tmp"));
    assert!(!temporary.exists(), "the temporary file is gone");

    // The file holds the kit and not the half written text of it.
    let text = std::fs::read_to_string(&path).expect("the kit is there");
    assert!(text.contains(SAMPLER_KIT_VERSION.to_string().as_str()));
}

#[test]
fn a_kit_that_does_not_exist_is_not_an_error() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    let read = sampler_kit::load_kit(&path).expect("the kit is read");

    assert_eq!(read, None);
}

#[test]
fn a_damaged_kit_is_reported_and_never_guessed() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    std::fs::write(&path, b"this is not = json").expect("the damage is written");

    let read = sampler_kit::load_kit(&path);

    assert!(read.is_err(), "the damaged kit is refused");
    assert!(
        read.unwrap_err().contains("damaged"),
        "the reason names the damage"
    );
}

#[test]
fn a_kit_of_an_unknown_revision_is_refused() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    let kit = SamplerKit {
        version: SAMPLER_KIT_VERSION + 1,
        pads: vec![empty_pad(); 4],
    };
    sampler_kit::save_kit(&path, &kit).expect("the kit is written");

    let read = sampler_kit::load_kit(&path);

    assert!(read.is_err(), "the unknown revision is refused");
    assert!(
        read.unwrap_err().contains("version"),
        "the reason names the revision"
    );
}

#[test]
fn a_kit_in_the_place_of_a_symbolic_link_is_refused() {
    #[cfg(unix)]
    {
        let directory = tempfile::tempdir().expect("the folder exists");
        let path = directory.path().join(SAMPLER_KIT_FILE_NAME);
        let other = directory.path().join("other.json");

        std::fs::write(&other, b"{}").expect("the file is written");
        std::os::unix::fs::symlink(&other, &path).expect("the link is made");

        let kit = kit_of(vec![empty_pad(); 4]);
        let written = sampler_kit::save_kit(&path, &kit);

        assert!(written.is_err(), "the link is refused");
        assert!(
            written.unwrap_err().contains("symbolic link"),
            "the reason names the link"
        );
    }
}

#[test]
fn a_gain_that_is_not_a_number_never_reaches_the_studio() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    let kit = kit_of(vec![SamplerKitPad {
        path: None,
        gain: f32::NAN,
        loop_enabled: false,
        choke_enabled: false,
    }]);
    sampler_kit::save_kit(&path, &kit).expect("the kit is written");

    let mut state = DjState::without_engine();
    let read = sampler_kit::load_kit(&path)
        .expect("the kit is read")
        .expect("the kit is there");

    state.restore_sampler_kit(&read);

    assert_eq!(state.sampler().pads[0].gain, DEFAULT_SAMPLE_GAIN);
}

#[test]
fn a_gain_outside_the_range_is_brought_back() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    let kit = kit_of(vec![
        SamplerKitPad {
            path: None,
            gain: 12.0,
            loop_enabled: false,
            choke_enabled: false,
        },
        SamplerKitPad {
            path: None,
            gain: -3.0,
            loop_enabled: false,
            choke_enabled: false,
        },
    ]);
    sampler_kit::save_kit(&path, &kit).expect("the kit is written");

    let mut state = DjState::without_engine();
    let read = sampler_kit::load_kit(&path)
        .expect("the kit is read")
        .expect("the kit is there");

    state.restore_sampler_kit(&read);

    assert_eq!(state.sampler().pads[0].gain, MAX_SAMPLE_GAIN);
    assert_eq!(state.sampler().pads[1].gain, MIN_SAMPLE_GAIN);
}

// ---------------------------------------------------------------------------
// The kit of the studio
// ---------------------------------------------------------------------------

#[test]
fn the_kit_follows_the_pads_of_the_studio() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    let mut state = DjState::without_engine();
    state.set_sampler_kit_path(path.clone());

    let _ = update(
        &mut state,
        DjMessage::SetSampleGain {
            slot: 0,
            gain: 0.25,
        },
    );
    let _ = update(&mut state, DjMessage::ToggleSampleLoop { slot: 1 });
    let _ = update(&mut state, DjMessage::ToggleSampleChoke { slot: 2 });

    let read = sampler_kit::load_kit(&path)
        .expect("the kit is read")
        .expect("the kit is there");

    assert_eq!(read.pads[0].gain, 0.25);
    assert!(read.pads[1].loop_enabled);
    assert!(read.pads[2].choke_enabled);
}

#[test]
fn a_kit_that_could_not_be_read_is_not_written() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    std::fs::write(&path, b"this is not = json").expect("the damage is written");

    let mut state = DjState::without_engine();
    state.set_sampler_kit_path(path.clone());
    state.lock_sampler_kit();

    let _ = update(
        &mut state,
        DjMessage::SetSampleGain {
            slot: 0,
            gain: 0.25,
        },
    );

    let text = std::fs::read_to_string(&path).expect("the kit is there");
    assert_eq!(
        text, "this is not = json",
        "the file of the user is left alone"
    );
}

#[test]
fn a_pad_whose_file_is_missing_does_not_take_the_others_with_it() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);
    let sample = write_sample(directory.path(), "hat.wav");

    let kit = kit_of(vec![
        SamplerKitPad {
            path: Some(directory.path().join("gone.wav")),
            gain: 0.5,
            loop_enabled: false,
            choke_enabled: false,
        },
        SamplerKitPad {
            path: Some(sample.clone()),
            gain: 1.5,
            loop_enabled: true,
            choke_enabled: true,
        },
    ]);
    sampler_kit::save_kit(&path, &kit).expect("the kit is written");

    let mut state = DjState::without_engine();
    let read = sampler_kit::load_kit(&path)
        .expect("the kit is read")
        .expect("the kit is there");

    let restore = state.restore_sampler_kit(&read);

    // The pad of the missing file is named…
    assert_eq!(restore.missing.len(), 1);
    assert_eq!(restore.missing[0].0, 0);
    assert_eq!(restore.missing[0].1, directory.path().join("gone.wav"));

    // … and the other pad of the kit is restored with all its values.
    assert_eq!(restore.loads.len(), 1);
    assert_eq!(restore.loads[0].0, 1);
    assert_eq!(restore.loads[0].1, sample);
    assert_eq!(state.sampler().pads[1].gain, 1.5);
    assert!(state.sampler().pads[1].loop_enabled);
    assert!(state.sampler().pads[1].choke_enabled);
}

#[test]
fn a_damaged_kit_leaves_the_pads_empty() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let path = directory.path().join(SAMPLER_KIT_FILE_NAME);

    std::fs::write(&path, b"this is not = json").expect("the damage is written");

    let state = DjState::without_engine();
    let read = sampler_kit::load_kit(&path);

    assert!(read.is_err());

    // The studio does not panic and the pads stay as they are.
    assert!(state.sampler().pads[0].path.is_none());
    assert_eq!(state.sampler().pads[0].gain, DEFAULT_SAMPLE_GAIN);
}

// ---------------------------------------------------------------------------
// The start of the application
// ---------------------------------------------------------------------------

#[test]
fn the_start_restores_the_pads_of_the_user() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let paths = temp_paths(directory.path());
    let config = paths.settings_file.parent().expect("the folder exists");
    std::fs::create_dir_all(config).expect("the folder is created");

    let sample = write_sample(directory.path(), "kick.wav");
    let kit = kit_of(vec![
        SamplerKitPad {
            path: Some(sample.clone()),
            gain: 0.75,
            loop_enabled: true,
            choke_enabled: true,
        },
        empty_pad(),
        empty_pad(),
        empty_pad(),
    ]);
    sampler_kit::save_kit(&config.join(SAMPLER_KIT_FILE_NAME), &kit).expect("the kit is written");

    let state = bootstrap_with(&paths);

    let pad = &state.dj.sampler().pads[0];
    assert_eq!(pad.path.as_deref(), Some(sample.as_path()));
    assert_eq!(pad.gain, 0.75);
    assert!(pad.loop_enabled);
    assert!(pad.choke_enabled);
}

#[test]
fn the_start_reports_a_sample_that_is_not_on_the_disk() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let paths = temp_paths(directory.path());
    let config = paths.settings_file.parent().expect("the folder exists");
    std::fs::create_dir_all(config).expect("the folder is created");

    let kit = kit_of(vec![SamplerKitPad {
        path: Some(directory.path().join("gone.wav")),
        gain: 1.0,
        loop_enabled: false,
        choke_enabled: false,
    }]);
    sampler_kit::save_kit(&config.join(SAMPLER_KIT_FILE_NAME), &kit).expect("the kit is written");

    let state = bootstrap_with(&paths);

    assert!(
        state
            .warnings
            .iter()
            .any(|warning| warning.contains("not on the disk any more")),
        "the missing sample is reported: {:?}",
        state.warnings
    );
}

#[test]
fn the_start_reports_a_damaged_kit() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let paths = temp_paths(directory.path());
    let config = paths.settings_file.parent().expect("the folder exists");
    std::fs::create_dir_all(config).expect("the folder is created");

    std::fs::write(config.join(SAMPLER_KIT_FILE_NAME), b"this is not = json")
        .expect("the damage is written");

    let state = bootstrap_with(&paths);

    assert!(
        state
            .warnings
            .iter()
            .any(|warning| warning.contains("sampler kit could not be read")),
        "the damaged kit is reported: {:?}",
        state.warnings
    );
    assert!(state.dj.sampler().pads[0].path.is_none());
}

#[test]
fn the_start_loads_the_samples_of_the_kit_in_the_background() {
    let directory = tempfile::tempdir().expect("the folder exists");
    let paths = temp_paths(directory.path());
    let config = paths.settings_file.parent().expect("the folder exists");
    std::fs::create_dir_all(config).expect("the folder is created");

    let sample = write_sample(directory.path(), "clap.wav");
    let kit = kit_of(vec![
        SamplerKitPad {
            path: Some(sample.clone()),
            gain: 1.0,
            loop_enabled: false,
            choke_enabled: false,
        },
        empty_pad(),
        empty_pad(),
        empty_pad(),
    ]);
    sampler_kit::save_kit(&config.join(SAMPLER_KIT_FILE_NAME), &kit).expect("the kit is written");

    let mut state = bootstrap_with(&paths);

    // The sample of the kit waits for the background load.
    let pending = state.dj.take_sampler_restore();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].0, 0);
    assert_eq!(pending[0].1, sample);

    // The load runs on a worker thread; the test calls the worker
    // directly, so that the engine really holds the sample.
    let Some(engine) = state.dj.engine().cloned() else {
        // A machine without an audio device loads the samples when the
        // streams are opened; nothing more to prove here.
        return;
    };

    let request = super::sampler::SampleRequest {
        slot: 0,
        path: sample.clone(),
        restored: true,
    };

    let result = super::sampler::load_into_engine(&engine, &request);
    super::sampler::apply_sample_loaded(&mut state.dj, request, result);

    assert!(
        state.dj.dispatched().iter().any(|command| matches!(
            command,
            EngineCommand::LoadSample { slot: 0, path } if path == &sample
        )),
        "the sample of the kit is loaded: {:?}",
        state.dj.dispatched()
    );
}
