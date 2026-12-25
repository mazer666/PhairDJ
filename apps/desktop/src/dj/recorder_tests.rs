// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/recorder_tests.rs — the tests of the master mix recorder.
//!
//! The tests drive the real engine: a recording is started through the
//! studio, the engine writes a WAV file, and the file is read back from
//! the disk.  No mock and no stub is involved.

use std::path::Path;

use super::recorder::{civil_date, format_duration, recording_file_name, unique_recording_path};
use super::*;

/// The frames of one rendered block.
const BLOCK_FRAMES: u32 = 256;

/// The sample rate of the engine of the tests.
const SAMPLE_RATE: u32 = 44_100;

/// A studio with a real engine and a recordings folder of its own.
///
/// The folder is a temporary directory: the recordings of the user are
/// never touched by a test.
fn studio_with_recordings_dir(directory: &Path) -> DjState {
    let mut state = DjState::new();
    state.set_recordings_dir(directory.to_path_buf());
    state
}

/// A short WAV file with a constant level.
///
/// The file is the shortest path to a signal on the master bus: the
/// sampler of the engine decodes it on the calling thread, so the
/// render is deterministic.
fn write_dc_wav(path: &Path, frames: u32, level: i16) {
    let mut data = Vec::with_capacity(frames as usize * 4);
    for _ in 0..frames {
        data.extend_from_slice(&level.to_le_bytes());
        data.extend_from_slice(&level.to_le_bytes());
    }

    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);

    std::fs::write(path, wav).expect("the audio file must be writable");
}

/// Play a constant signal into the master bus.
///
/// The signal reaches the recorder of the engine, so that the recording
/// holds more than silence.
fn play_test_signal(state: &DjState, directory: &Path) {
    let sample = directory.join("recorder_input.wav");
    if !sample.exists() {
        write_dc_wav(&sample, SAMPLE_RATE / 2, 8_000);
    }

    let Some(engine) = state.engine() else {
        return;
    };

    engine
        .load_sample(0, &sample)
        .expect("the sample must load");
    engine.trigger_sample(0).expect("the sample must sound");
}

/// Render blocks into the engine, so that the recorder has frames.
fn render_blocks(state: &DjState, blocks: u32) {
    let Some(engine) = state.engine() else {
        return;
    };

    for _ in 0..blocks {
        engine
            .render_block(BLOCK_FRAMES)
            .expect("the render must succeed");
    }
}

/// The size of a file, or zero when it does not exist.
fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

#[test]
fn a_recording_writes_a_wav_file_into_the_folder_of_the_user() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut state = studio_with_recordings_dir(folder.path());

    state.toggle_recording();

    let recording = state.recording();
    assert!(recording.active, "the recording must run");
    let path = recording.path.clone().expect("the file of the recording");

    assert_eq!(
        path.parent(),
        Some(folder.path()),
        "the recording must live in the folder of the user"
    );
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .expect("a file name");
    assert!(
        name.starts_with("PhairDJ-Mix-") && name.ends_with(".wav"),
        "the name of a recording must carry the moment: {name}"
    );

    // The signal has to reach the recorder, so that the file holds
    // more than a header.
    play_test_signal(&state, folder.path());
    render_blocks(&state, 16);

    state.toggle_recording();

    assert!(!state.recording().active, "the recording must be stopped");
    assert_eq!(
        state.recording().last_saved.as_deref(),
        Some(path.as_path()),
        "the file of the recording must be named in the state"
    );
    assert!(
        file_size(&path) > 44,
        "the recording must hold audio, got {} bytes",
        file_size(&path)
    );

    let bytes = std::fs::read(&path).expect("the recording must be on disk");
    assert!(
        bytes.len() > 44,
        "the recording must hold more than a header, got {} bytes",
        bytes.len()
    );
    assert_eq!(&bytes[0..4], b"RIFF", "the recording must be a RIFF file");
    assert_eq!(&bytes[8..12], b"WAVE", "the recording must be a WAVE file");
    assert!(
        bytes[44..].iter().any(|byte| *byte != 0),
        "the recording must not be silent"
    );
}

#[test]
fn the_timer_of_the_recording_counts_the_captured_frames() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut state = studio_with_recordings_dir(folder.path());

    state.toggle_recording();
    assert_eq!(
        state.recording().elapsed_seconds,
        0,
        "the timer starts at zero"
    );

    play_test_signal(&state, folder.path());
    render_blocks(&state, 200);

    // The tick of the studio reads the running time from the engine.
    state.refresh();

    let engine = state.engine().expect("the engine must run");
    let captured = engine.recorded_frames();
    assert!(captured > 0, "the recorder must have captured frames");
    assert_eq!(
        state.recording().elapsed_seconds,
        captured / u64::from(SAMPLE_RATE),
        "the timer must count the captured frames"
    );

    state.toggle_recording();
}

#[test]
fn a_second_recording_does_not_overwrite_the_first_one() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut state = studio_with_recordings_dir(folder.path());

    state.toggle_recording();
    play_test_signal(&state, folder.path());
    render_blocks(&state, 8);
    state.toggle_recording();

    let first = state
        .recording()
        .last_saved
        .clone()
        .expect("the first recording must be named");

    // A second recording in the same second must not take the file of
    // the first one.
    state.toggle_recording();
    render_blocks(&state, 8);
    state.toggle_recording();

    let second = state
        .recording()
        .last_saved
        .clone()
        .expect("the second recording must be named");

    assert_ne!(first, second, "the two recordings must be two files");
    assert!(
        first.exists() && second.exists(),
        "both recordings must stay on disk"
    );
}

#[test]
fn the_reopening_of_the_streams_closes_the_recording() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut state = studio_with_recordings_dir(folder.path());

    state.toggle_recording();
    play_test_signal(&state, folder.path());
    render_blocks(&state, 8);

    let path = state
        .recording()
        .path
        .clone()
        .expect("the file of the recording");

    // The streams are opened again: the recording of the user has to
    // be closed before the engine is replaced.
    let outcome = state.reopen_audio(&phairdj_core::config::Settings::default());

    assert!(!state.recording().active, "the recording must be closed");
    assert_eq!(
        state.recording().last_saved.as_deref(),
        Some(path.as_path()),
        "the file of the recording must be named in the state"
    );
    assert!(
        file_size(&path) > 44,
        "the file of the recording must hold audio"
    );

    let notice = state.last_notice().expect("a notice of the session");
    assert!(
        notice.contains("master mix was saved"),
        "the notice must name the closed recording: {notice}"
    );
    assert!(
        outcome.engine_ready,
        "the engine must run after the reopening"
    );
}

#[test]
fn the_button_of_the_studio_shows_the_state_of_the_recorder() {
    let idle = RecordingState::default();
    assert_eq!(recording_button_label(&idle), "REC");

    let running = RecordingState {
        active: true,
        elapsed_seconds: 12,
        ..RecordingState::default()
    };
    assert_eq!(recording_button_label(&running), "REC 00:12");

    let long = RecordingState {
        active: true,
        elapsed_seconds: 75,
        ..RecordingState::default()
    };
    assert_eq!(recording_button_label(&long), "REC 01:15");
}

#[test]
fn a_recording_without_a_folder_of_the_user_is_refused() {
    let mut state = DjState::new();

    state.toggle_recording();

    assert!(
        !state.recording().active,
        "the recording must not start without a folder"
    );
    assert!(
        state.last_error().is_some(),
        "the studio must say why the recording did not start"
    );
}

#[test]
fn the_name_of_a_recording_carries_the_moment_of_the_recording() {
    // The first of January 2026, 12:00:00 UTC.
    let name = recording_file_name(1_767_268_800);
    assert_eq!(name, "PhairDJ-Mix-20260101-120000");
}

#[test]
fn the_civil_date_of_the_calendar_is_exact() {
    assert_eq!(civil_date(0), (1970, 1, 1));
    assert_eq!(civil_date(19_723), (2024, 1, 1));
    // The day before a leap day and the leap day itself.
    assert_eq!(civil_date(19_782), (2024, 2, 29));
    assert_eq!(civil_date(19_783), (2024, 3, 1));
}

#[test]
fn the_duration_is_written_as_minutes_and_seconds() {
    assert_eq!(format_duration(0), "00:00");
    assert_eq!(format_duration(9), "00:09");
    assert_eq!(format_duration(61), "01:01");
    assert_eq!(format_duration(3_661), "61:01");
}

#[test]
fn the_path_of_a_recording_is_unique() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let name = "PhairDJ-Mix-20260101-120000";

    let first = unique_recording_path(folder.path(), name);
    assert_eq!(first, folder.path().join("PhairDJ-Mix-20260101-120000.wav"));

    std::fs::write(&first, b"RIFF").expect("the file must be writable");
    let second = unique_recording_path(folder.path(), name);
    assert_eq!(
        second,
        folder.path().join("PhairDJ-Mix-20260101-120000-2.wav"),
        "a second recording must not take the file of the first one"
    );
}

#[test]
fn a_message_of_the_recorder_is_recognised() {
    // The studio asks the recorder whether a message belongs to it, so
    // the row of the recorder only stands when the recorder has
    // something to say.
    assert!(is_recorder_notice(
        "The master mix was saved as PhairDJ-Mix-20260101-120000.wav (03:21)."
    ));
    assert!(is_recorder_notice(
        "The master mix could not be recorded (the device is gone)."
    ));

    assert!(!is_recorder_notice("The track was loaded onto deck A."));
    assert!(!is_recorder_notice(""));
}
