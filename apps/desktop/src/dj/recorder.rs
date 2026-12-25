// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/recorder.rs — the master mix recorder of the studio (RECORD-001).
//!
//! The recorder writes the master output of the engine — the signal
//! behind the peak limiter — into a WAV file.  The capture itself lives
//! in the engine (`engines/phairdj-audio`); this module is the studio
//! side of it: the button, the timer and the file of the recording.
//!
//! The file belongs to the user.  It is written into the recordings
//! folder of the user, it carries the moment of the recording in its
//! name and it is never touched again by the application: the studio
//! reads the statistics of the recording and reports them.
//!
//! The rules of the module:
//!
//!   * the studio never records without the engine: a machine without
//!     an audio device says so instead of writing an empty file;
//!   * a running recording is closed before the audio streams are
//!     opened again, so that the file of the user is never truncated by
//!     a change of the device;
//!   * the name of a file is unique: a second recording in the same
//!     second does not overwrite the first one.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

/// The name of a recording, without the folder and without the suffix.
const RECORDING_NAME: &str = "PhairDJ-Mix";

/// The suffix of a recording file.
const RECORDING_SUFFIX: &str = "wav";

/// The subject every message of the recorder carries.
///
/// The subject is the one place that knows the wording of the
/// recorder: the panels ask [`is_recorder_notice`] whether a message
/// belongs to the recorder, instead of repeating the words of the
/// recorder themselves.
const RECORDER_SUBJECT: &str = "master mix";

/// True when a message of the studio belongs to the recorder.
///
/// The row of the recorder in the studio only stands while the recorder
/// has something to say: while a recording runs, or when the last
/// message of the studio is about the master mix.
pub fn is_recorder_notice(message: &str) -> bool {
    message.contains(RECORDER_SUBJECT)
}

/// The state of the master mix recorder.
///
/// The state is the truth about what the recorder of the engine does:
/// the studio asks the engine for the running time and the engine
/// answers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingState {
    /// True while a recording runs.
    pub active: bool,
    /// The file the recording is written into.
    pub path: Option<PathBuf>,
    /// The seconds the recording has run.
    pub elapsed_seconds: u64,
    /// The file of the last recording.
    pub last_saved: Option<PathBuf>,
    /// The frames the capture had to drop in the last recording.
    pub last_dropped_frames: u64,
}

/// The label of the recording button of the studio.
///
/// The button carries the running time of the recording, so that the
/// user sees how long the mix has been running.
pub fn recording_button_label(state: &RecordingState) -> String {
    if state.active {
        format!("REC {}", format_duration(state.elapsed_seconds))
    } else {
        String::from("REC")
    }
}

/// A duration as minutes and seconds.
///
/// The format is the one of a mixer: `MM:SS`.
pub fn format_duration(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

impl DjState {
    /// The state of the master mix recorder.
    pub fn recording(&self) -> &RecordingState {
        &self.recording
    }

    /// Set the folder the recordings of the user are written into.
    pub fn set_recordings_dir(&mut self, path: PathBuf) {
        self.recordings_dir = Some(path);
    }

    /// Start or stop the recording of the master mix.
    ///
    /// The message of the interface is a switch: a running recording is
    /// stopped, an idle recorder is started.
    pub fn toggle_recording(&mut self) {
        if self.recording.active {
            self.stop_recording();
        } else {
            self.start_recording();
        }
    }

    /// Start the recording of the master mix.
    ///
    /// The file of the recording is written into the recordings folder
    /// of the user; the folder appears when the first recording starts.
    /// A recording that cannot be started is reported, never pretended.
    fn start_recording(&mut self) {
        let Some(engine) = self.engine.clone() else {
            self.errors.push(format!(
                "The audio engine is not running: the {RECORDER_SUBJECT} cannot be recorded."
            ));
            return;
        };

        let Some(directory) = self.recordings_dir.clone() else {
            self.errors.push(
                format!("The recordings folder of the user is unknown: the {RECORDER_SUBJECT} cannot be recorded."),
            );
            return;
        };

        if let Err(error) = phairdj_core::config::ensure_private_dir(&directory) {
            self.errors.push(format!(
                "The recordings folder could not be prepared ({}): {error}",
                directory.display()
            ));
            return;
        }

        let path = unique_recording_path(&directory, &recording_file_name(now_seconds()));

        match engine.start_recording(&path) {
            Ok(()) => {
                let name = file_name_of(&path);
                self.recording.active = true;
                self.recording.path = Some(path);
                self.recording.elapsed_seconds = 0;
                self.recording.last_dropped_frames = 0;
                self.notice = Some(format!("The {RECORDER_SUBJECT} is recorded into {name}."));
            }
            Err(error) => self.errors.push(format!(
                "The {RECORDER_SUBJECT} could not be recorded ({error})."
            )),
        }
    }

    /// Stop the recording of the master mix.
    ///
    /// The function returns the notice that names the file that was
    /// written, when a recording was running.  The notice is `None`
    /// when no recording was running: stopping an idle recorder is not
    /// a fact of the session.
    pub(super) fn stop_recording(&mut self) -> Option<String> {
        if !self.recording.active {
            return None;
        }

        let path = self.recording.path.clone();

        let Some(engine) = self.engine.clone() else {
            self.recording.active = false;
            self.recording.path = None;
            self.errors.push(format!(
                "The audio engine is gone: the {RECORDER_SUBJECT} recording was not closed."
            ));
            return None;
        };

        let stats = match engine.stop_recording() {
            Ok(stats) => stats,
            Err(error) => {
                self.recording.active = false;
                self.recording.path = None;
                self.errors.push(format!(
                    "The {RECORDER_SUBJECT} recording could not be closed ({error})."
                ));
                return None;
            }
        };

        let seconds = if stats.sample_rate > 0 {
            stats.frames_written / u64::from(stats.sample_rate)
        } else {
            0
        };

        self.recording.active = false;
        self.recording.path = None;
        self.recording.elapsed_seconds = seconds;
        self.recording.last_saved = path.clone();
        self.recording.last_dropped_frames = stats.dropped_frames;

        let name = path
            .as_deref()
            .map(file_name_of)
            .unwrap_or_else(|| String::from("the recording"));

        let mut notice = format!(
            "The {RECORDER_SUBJECT} was saved as {name} ({}).",
            format_duration(seconds)
        );

        if stats.dropped_frames > 0 {
            notice.push_str(&format!(
                " {} frames were dropped while the file was written.",
                stats.dropped_frames
            ));
        }

        self.notice = Some(notice.clone());
        Some(notice)
    }
}

// ---------------------------------------------------------------------------
// The name of a recording
// ---------------------------------------------------------------------------

/// The name of a recording file for a moment in time.
///
/// The stamp is the UTC time of the moment: the names of the recordings
/// of a set sort chronologically, on every machine and in every time
/// zone.
pub(super) fn recording_file_name(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    let (year, month, day) = civil_date(days);

    format!(
        "{RECORDING_NAME}-{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / 3_600,
        (rest % 3_600) / 60,
        rest % 60
    )
}

/// The path of a recording file that does not exist yet.
///
/// A recording of the same second does not overwrite the first one: the
/// name carries a counter until the name is free.
pub(super) fn unique_recording_path(directory: &Path, name: &str) -> PathBuf {
    let mut candidate = directory.join(format!("{name}.{RECORDING_SUFFIX}"));
    let mut counter = 2;

    while candidate.exists() {
        candidate = directory.join(format!("{name}-{counter}.{RECORDING_SUFFIX}"));
        counter += 1;
    }

    candidate
}

/// The name of a file without its folder.
fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

/// The current time in seconds since the epoch.
fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// The calendar date of a number of days since the epoch.
///
/// The conversion is the civil calendar of Howard Hinnant: it is exact
/// for every day of the calendar and needs no table of months.
pub(super) fn civil_date(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;

    let day_of_era = (shifted - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_of_year = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_of_year + 2) / 5 + 1) as u32;
    let month = if month_of_year < 10 {
        month_of_year + 3
    } else {
        month_of_year - 9
    } as u32;

    (if month <= 2 { year + 1 } else { year }, month, day)
}
