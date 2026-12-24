// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! audit.rs — the audit log of the MCP bridge.
//!
//! Requirements: PLUG-008 (agent tool audit and rate limiting),
//! SEC-005 criterion 3 (every call, including refusals, is logged).
//!
//! Every call that reaches the bridge produces exactly one entry: the
//! calls that were allowed, the calls that were refused because the tool
//! is unknown, because the permission was missing, because the arguments
//! were malformed and the calls that were rejected by the rate limit.
//!
//! An entry carries the time of the call, the name of the tool, the scope
//! the tool needed, whether the call was permitted and the outcome.  It
//! carries no audio content and no track path (PLUG-008 criterion 4): the
//! arguments of a call are not written to the log, only the name of the
//! tool and the scope it belongs to.
//!
//! The log can be kept in memory alone or written into a file next to the
//! other user data.  Such a file is created with mode 0600 and a symbolic
//! link in its place is refused, so that the log cannot be redirected
//! into a file the application does not own (SEC-004 criterion 3).

use std::io::Write;
use std::path::{Path, PathBuf};

use phairdj_core::config::diagnostics::file_mode;
use serde::{Deserialize, Serialize};

use crate::mcp::McpError;

/// One recorded call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEntry {
    /// The time of the call in milliseconds since the Unix epoch.
    pub timestamp_ms: u64,
    /// The name of the tool the agent called.
    pub tool: String,
    /// The scope the tool needed, or `unknown` for a tool that is not
    /// part of the curated set.
    pub scope: String,
    /// Whether the call was permitted and handed to the backend.
    pub allowed: bool,
    /// What happened to the call: `ok`, `unknown_tool`, `permission_denied`,
    /// `invalid_arguments`, `rate_limited` or `failed`.
    pub outcome: String,
}

impl AuditEntry {
    /// Build an entry.
    pub fn new(
        timestamp_ms: u64,
        tool: impl Into<String>,
        scope: impl Into<String>,
        allowed: bool,
        outcome: impl Into<String>,
    ) -> Self {
        Self {
            timestamp_ms,
            tool: tool.into(),
            scope: scope.into(),
            allowed,
            outcome: outcome.into(),
        }
    }
}

/// The audit log of the bridge.
///
/// The log keeps its entries in memory and, when a file was configured,
/// writes every entry into that file as one JSON document per line.
#[derive(Debug, Clone, Default)]
pub struct AuditLog {
    /// The recorded entries, oldest first.
    entries: Vec<AuditEntry>,
    /// The file the entries are written into, if one was configured.
    sink: Option<PathBuf>,
}

impl AuditLog {
    /// A log that keeps its entries in memory only.
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// A log that writes its entries into a file.
    ///
    /// The file is created with mode 0600.  A symbolic link in its place is
    /// refused, and so is a symbolic link in the place of its directory.
    pub fn with_file(path: impl Into<PathBuf>) -> Result<Self, McpError> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                phairdj_core::config::ensure_private_dir(parent).map_err(|error| {
                    McpError::AuditFailed {
                        message: format!(
                            "the directory '{}' could not be prepared: {error}",
                            parent.display()
                        ),
                    }
                })?;
            }
        }
        refuse_symbolic_link(&path)?;
        create_private_file(&path)?;
        Ok(Self {
            entries: Vec::new(),
            sink: Some(path),
        })
    }

    /// The file the entries are written into, if one was configured.
    pub fn sink(&self) -> Option<&Path> {
        self.sink.as_deref()
    }

    /// Record one call.
    ///
    /// The entry is kept in memory even when the file cannot be written;
    /// the error is reported to the caller.  A refusal that could not be
    /// recorded is reported to the agent as a failure of the bridge, so
    /// that it is never silently dropped (SEC-005 criterion 3).
    pub fn record(&mut self, entry: AuditEntry) -> Result<(), McpError> {
        self.entries.push(entry.clone());
        let Some(path) = self.sink.clone() else {
            return Ok(());
        };
        append_entry(&path, &entry)
    }

    /// The recorded entries, oldest first.
    pub fn entries(&self) -> &[AuditEntry] {
        &self.entries
    }

    /// The number of recorded entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when nothing has been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Remove every entry from the memory of the log.
    ///
    /// The file, when one was configured, is not touched.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// The log as plain text, one line per entry.
    ///
    /// This is the export the user receives (PLUG-008 criterion 3): a text
    /// document that can be read in any editor.
    pub fn export_text(&self) -> String {
        let mut text = String::new();
        for entry in &self.entries {
            text.push_str(&format_timestamp(entry.timestamp_ms));
            text.push_str(" tool=");
            text.push_str(&entry.tool);
            text.push_str(" scope=");
            text.push_str(&entry.scope);
            text.push_str(" allowed=");
            text.push_str(if entry.allowed { "true" } else { "false" });
            text.push_str(" outcome=");
            text.push_str(&entry.outcome);
            text.push('\n');
        }
        text
    }
}

/// Refuse a path that is a symbolic link.
fn refuse_symbolic_link(path: &Path) -> Result<(), McpError> {
    phairdj_core::config::diagnostics::refuse_symbolic_link(path).map_err(|_| {
        McpError::AuditFailed {
            message: format!(
                "'{}' is a symbolic link; refusing to use it",
                path.display()
            ),
        }
    })
}

/// Create the log file with the permissions of user data.
fn create_private_file(path: &Path) -> Result<(), McpError> {
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(file_mode());
    }
    options.open(path).map_err(|error| McpError::AuditFailed {
        message: format!("'{}' could not be opened: {error}", path.display()),
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(file_mode())).map_err(
            |error| McpError::AuditFailed {
                message: format!(
                    "the permissions of '{}' could not be set: {error}",
                    path.display()
                ),
            },
        )?;
    }

    Ok(())
}

/// Append one entry to the log file.
fn append_entry(path: &Path, entry: &AuditEntry) -> Result<(), McpError> {
    // The path is checked again before every write: between two calls the
    // file could have been replaced by a symbolic link.
    refuse_symbolic_link(path)?;

    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(path)
        .map_err(|error| McpError::AuditFailed {
            message: format!("'{}' could not be opened: {error}", path.display()),
        })?;

    let mut line = serde_json::to_string(entry).map_err(|error| McpError::AuditFailed {
        message: format!("the entry could not be serialised: {error}"),
    })?;
    line.push('\n');

    file.write_all(line.as_bytes())
        .map_err(|error| McpError::AuditFailed {
            message: format!("'{}' could not be written: {error}", path.display()),
        })
}

/// Format a time in milliseconds as an ISO 8601 timestamp in UTC.
///
/// The conversion is done here instead of through a date library: the
/// bridge must not grow a dependency for a log line.
fn format_timestamp(timestamp_ms: u64) -> String {
    let seconds = (timestamp_ms / 1000) as i64;
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds_of_day / 3600,
        (seconds_of_day % 3600) / 60,
        seconds_of_day % 60
    )
}

/// Convert a number of days since the Unix epoch into a calendar date.
///
/// The algorithm is the one of Howard Hinnant: it is exact for every day
/// of the proleptic Gregorian calendar and needs no lookup table.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_carries_the_five_recorded_facts() {
        let entry = AuditEntry::new(
            1_700_000_000_000,
            "search_library",
            "library_read",
            true,
            "ok",
        );
        assert_eq!(entry.timestamp_ms, 1_700_000_000_000);
        assert_eq!(entry.tool, "search_library");
        assert_eq!(entry.scope, "library_read");
        assert!(entry.allowed);
        assert_eq!(entry.outcome, "ok");
    }

    #[test]
    fn the_log_keeps_the_entries_in_order() {
        let mut log = AuditLog::in_memory();
        log.record(AuditEntry::new(1, "a", "read_only", true, "ok"))
            .expect("recorded");
        log.record(AuditEntry::new(2, "b", "read_only", false, "unknown_tool"))
            .expect("recorded");
        assert_eq!(log.len(), 2);
        assert_eq!(log.entries()[0].tool, "a");
        assert_eq!(log.entries()[1].outcome, "unknown_tool");
    }

    #[test]
    fn the_export_is_one_line_per_entry() {
        let mut log = AuditLog::in_memory();
        log.record(AuditEntry::new(0, "list_macros", "read_only", true, "ok"))
            .expect("recorded");
        let text = log.export_text();
        assert_eq!(text.lines().count(), 1);
        assert!(text.contains("tool=list_macros"));
        assert!(text.contains("allowed=true"));
        assert!(text.contains("outcome=ok"));
    }

    #[test]
    fn the_timestamp_is_rendered_in_utc() {
        assert_eq!(format_timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_timestamp(1_700_000_000_000), "2023-11-14T22:13:20Z");
    }
}
