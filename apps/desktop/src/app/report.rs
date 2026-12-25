// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! report.rs — the diagnostic report of the running shell (DOC-004).
//!
//! The report names the version, the resolved paths, the effective
//! configuration and the state of the library. It contains no track path
//! and no audio data, and the export never leaves the machine.
//!
//! The report carries the live telemetry of the engine as well: the
//! state of the engine next to the state of the interface.  A bug report
//! that only names the configuration cannot explain why the deck did not
//! move; the telemetry can.

use std::path::{Path, PathBuf};

use phairdj_core::config::DiagnosticReport;

use super::AppState;
use crate::dj::TelemetryRow;
use crate::model;

// ---------------------------------------------------------------------------
// The diagnostic report (DOC-004)
// ---------------------------------------------------------------------------

/// The diagnostic report of the running application.
///
/// The backends are named as they are: the audio engine is connected with
/// the milestone M2, the inference with M5. A report that claims more than
/// the application does would be a lie in a bug report.
pub fn diagnostic_report(state: &AppState) -> DiagnosticReport {
    let mut report = phairdj_core::config::diagnostic_report(
        &state.settings,
        &state.diagnostics,
        "not connected yet (milestone M2)",
        "onnx, not connected yet (milestone M5)",
    );

    report
        .library_counts
        .push(("tracks".into(), state.track_count.to_string()));
    report.library_counts.push((
        "shown after the filter".into(),
        state.visible_tracks.len().to_string(),
    ));
    report.library_counts.push((
        "last scan".into(),
        match state.last_scan_at_ms {
            Some(moment) => model::format_timestamp(moment),
            None => "never".to_string(),
        },
    ));
    report
        .notes
        .push("The report contains no track path and no audio data.".to_string());
    report.notes.push(format!(
        "The controls of the mixer were written into the settings file {} time(s).",
        state.mixer_session_writes
    ));
    for warning in &state.warnings {
        report.notes.push(warning.clone());
    }

    report
}

/// Write the diagnostic report to a plain text file.
///
/// The file is written with the permissions SEC-004 demands and never
/// leaves the machine.  The telemetry of the engine is written into the
/// file as its own section, so that the bug report shows the state of
/// the engine next to the state of the interface.
pub fn write_diagnostic_dump(
    report: &DiagnosticReport,
    telemetry: &[TelemetryRow],
    directory: &Path,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(directory).map_err(|error| {
        format!(
            "The directory {} could not be created: {error}",
            directory.display()
        )
    })?;
    phairdj_core::config::ensure_private_dir(directory)
        .map_err(|error| format!("The directory is not private: {error}"))?;

    let name = format!("phairdj-diagnostics-{}.txt", model::now_unix_ms());
    let path = directory.join(name);
    let text = render_report(report, telemetry);

    std::fs::write(&path, text)
        .map_err(|error| format!("The file {} could not be written: {error}", path.display()))?;
    phairdj_core::config::ensure_private_file(&path)
        .map_err(|error| format!("The file is not private: {error}"))?;

    Ok(path)
}

/// The report as it is written into the file.
///
/// The report of the core and the telemetry of the engine are rendered
/// into one text, so that the file of the bug report holds everything
/// that was known when the user pressed the button.
pub fn render_report(report: &DiagnosticReport, telemetry: &[TelemetryRow]) -> String {
    let mut text = report.render();

    text.push_str("\nlive audio telemetry\n--------------------\n");
    for (label, value) in telemetry {
        text.push_str(&format!("{label}: {value}\n"));
    }

    text
}

// ---------------------------------------------------------------------------
// The status line of the window
// ---------------------------------------------------------------------------

/// The status line of the window.
///
/// Every part comes from the real state: the row count of the database,
/// the time of the last scan and the last error.
pub fn status_summary(state: &AppState) -> String {
    let mut parts = Vec::new();

    if state.track_count == 0 {
        parts.push(model::empty_library_notice().to_string());
    } else {
        parts.push(format!("{} tracks in the database", state.track_count));
    }

    parts.push(match state.last_scan_at_ms {
        Some(moment) => format!("last scan: {}", model::format_timestamp(moment)),
        None => "last scan: never".to_string(),
    });

    if let Some(error) = state.last_error.as_ref() {
        parts.push(format!("last error: {error}"));
    }

    parts.join("  |  ")
}
