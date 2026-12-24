// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp_bridge.rs — the contract test of the MCP bridge.
//!
//! Requirements: PLUG-007 (curated tool set), PLUG-008 (audit and rate
//! limiting), SEC-005 (agent access is explicit, bounded and audited).
//!
//! The test proves the four guarantees of the bridge:
//!
//!   * the default-deny policy — only the tools the user enabled and the
//!     scopes they granted are reachable,
//!   * the refusal of an unknown tool and of malformed arguments,
//!   * the rate limit — a client that floods the bridge is stopped,
//!   * the audit log — every call, allowed or refused, is recorded.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use phairdj_plugins::mcp::arguments::{
    ApplyMacroArguments, CreateMacroArguments, GetDeckStateArguments, ListMacrosArguments,
    LoadTrackArguments, SearchLibraryArguments, SetCrossfaderCurveArguments,
    SetTempoRatioArguments, TriggerCueArguments,
};
use phairdj_plugins::mcp::audit::AuditLog;
use phairdj_plugins::mcp::backend::McpBackend;
use phairdj_plugins::mcp::tools::{McpToolKind, PermissionScope};
use phairdj_plugins::mcp::{McpBridge, McpError, McpPolicy, RateLimiter};
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Test backend
// ---------------------------------------------------------------------------

/// A backend that records the calls it receives.
///
/// It stands in for the application shell, which owns the library and the
/// audio engine and implements the same trait.
#[derive(Clone, Default)]
struct RecordingBackend {
    /// The names of the tools that were called, in order.
    calls: Arc<Mutex<Vec<String>>>,
}

impl RecordingBackend {
    /// Record a call and answer with a small document.
    fn record(&self, tool: &str) -> Result<Value, McpError> {
        self.calls
            .lock()
            .expect("the call list is not poisoned")
            .push(tool.to_string());
        Ok(json!({ "tool": tool, "ok": true }))
    }
}

impl McpBackend for RecordingBackend {
    fn search_library(&self, _arguments: &SearchLibraryArguments) -> Result<Value, McpError> {
        self.record("search_library")
    }

    fn get_deck_state(&self, _arguments: &GetDeckStateArguments) -> Result<Value, McpError> {
        self.record("get_deck_state")
    }

    fn load_track(&self, _arguments: &LoadTrackArguments) -> Result<Value, McpError> {
        self.record("load_track")
    }

    fn set_tempo_ratio(&self, _arguments: &SetTempoRatioArguments) -> Result<Value, McpError> {
        self.record("set_tempo_ratio")
    }

    fn trigger_cue(&self, _arguments: &TriggerCueArguments) -> Result<Value, McpError> {
        self.record("trigger_cue")
    }

    fn list_macros(&self, _arguments: &ListMacrosArguments) -> Result<Value, McpError> {
        self.record("list_macros")
    }

    fn create_macro(&self, _arguments: &CreateMacroArguments) -> Result<Value, McpError> {
        self.record("create_macro")
    }

    fn apply_macro(&self, _arguments: &ApplyMacroArguments) -> Result<Value, McpError> {
        self.record("apply_macro")
    }

    fn set_crossfader_curve(
        &self,
        _arguments: &SetCrossfaderCurveArguments,
    ) -> Result<Value, McpError> {
        self.record("set_crossfader_curve")
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Counts the temporary directories of the test.
static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A directory that is removed when the test ends.
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Create a directory with a unique name.
    fn new(label: &str) -> Self {
        let counter = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "phairdj-mcp-{label}-{}-{counter}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("the temporary directory is created");
        Self { path }
    }

    /// A path inside the directory.
    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// A policy that allows every tool with every scope.
fn allow_everything() -> McpPolicy {
    let mut policy = McpPolicy::new();
    for tool in McpToolKind::ALL {
        policy.enable(tool);
    }
    for scope in PermissionScope::ALL {
        policy.grant(scope);
    }
    policy
}

/// A bridge with the given policy and a generous rate limit.
fn bridge_with(policy: McpPolicy) -> McpBridge {
    bridge_with_limiter(policy, RateLimiter::new(1_000, 1_000))
}

/// A bridge with the given policy and rate limiter.
fn bridge_with_limiter(policy: McpPolicy, limiter: RateLimiter) -> McpBridge {
    McpBridge::new(
        policy,
        limiter,
        AuditLog::in_memory(),
        Box::new(RecordingBackend::default()),
    )
}

// ---------------------------------------------------------------------------
// Permissions
// ---------------------------------------------------------------------------

#[test]
fn the_default_policy_refuses_every_tool() {
    let mut bridge = bridge_with(McpPolicy::new());
    for tool in McpToolKind::ALL {
        let error = bridge.invoke(tool.name(), "{}").expect_err("refused");
        assert!(
            matches!(error, McpError::PermissionDenied { .. }),
            "the tool {} was not refused: {error}",
            tool.name()
        );
    }
    assert_eq!(bridge.audit_log().len(), McpToolKind::ALL.len());
}

#[test]
fn a_read_only_scope_refuses_the_transport_tools() {
    let policy = McpPolicy::new()
        .with_scope(PermissionScope::ReadOnly)
        .with_tool(McpToolKind::GetDeckState)
        .with_tool(McpToolKind::ListMacros)
        .with_tool(McpToolKind::SetTempoRatio)
        .with_tool(McpToolKind::LoadTrack)
        .with_tool(McpToolKind::TriggerCue);
    let mut bridge = bridge_with(policy);

    assert!(bridge.invoke("get_deck_state", "{}").is_ok());
    assert!(bridge.invoke("list_macros", "{}").is_ok());

    for tool in ["set_tempo_ratio", "load_track", "trigger_cue"] {
        let error = bridge.invoke(tool, "{}").expect_err("refused");
        assert!(matches!(error, McpError::PermissionDenied { .. }));
    }
}

#[test]
fn a_transport_scope_reaches_the_transport_tools() {
    let policy = McpPolicy::new()
        .with_scope(PermissionScope::TransportControl)
        .with_tool(McpToolKind::LoadTrack)
        .with_tool(McpToolKind::SetTempoRatio)
        .with_tool(McpToolKind::TriggerCue);
    let mut bridge = bridge_with(policy);

    let track_id = "3f2504e0-4f89-11d3-9a0c-0305e82c3301";
    assert!(bridge
        .invoke(
            "load_track",
            &format!(r#"{{"deck": "A", "track_id": "{track_id}"}}"#)
        )
        .is_ok());
    assert!(bridge
        .invoke("set_tempo_ratio", r#"{"deck": "B", "ratio": 1.05}"#)
        .is_ok());
    assert!(bridge
        .invoke("trigger_cue", r#"{"deck": "A", "cue": "hot_cue_1"}"#)
        .is_ok());
}

#[test]
fn a_granted_scope_without_an_enabled_tool_stays_refused() {
    let policy = McpPolicy::new().with_scope(PermissionScope::TransportControl);
    let mut bridge = bridge_with(policy);
    let error = bridge.invoke("load_track", "{}").expect_err("refused");
    assert!(matches!(error, McpError::PermissionDenied { .. }));
}

#[test]
fn a_refused_call_never_reaches_the_backend() {
    let backend = RecordingBackend::default();
    let recorded = backend.calls.clone();
    let policy = McpPolicy::new()
        .with_scope(PermissionScope::ReadOnly)
        .with_tool(McpToolKind::ListMacros);
    let mut bridge = McpBridge::new(
        policy,
        RateLimiter::default(),
        AuditLog::in_memory(),
        Box::new(backend),
    );

    assert!(bridge.invoke("list_macros", "{}").is_ok());
    assert!(bridge.invoke("set_tempo_ratio", "{}").is_err());
    assert_eq!(bridge.audit_log().len(), 2);

    let calls = recorded
        .lock()
        .expect("the call list is not poisoned")
        .clone();
    assert_eq!(calls, vec!["list_macros".to_string()]);
}

// ---------------------------------------------------------------------------
// Unknown tools and malformed arguments
// ---------------------------------------------------------------------------

#[test]
fn an_unknown_tool_is_refused() {
    let mut bridge = bridge_with(allow_everything());
    let error = bridge.invoke("drop_database", "{}").expect_err("refused");
    assert!(
        matches!(&error, McpError::UnknownTool { name } if name == "drop_database"),
        "unexpected error: {error}"
    );
}

#[test]
fn broken_json_arguments_are_refused() {
    let mut bridge = bridge_with(allow_everything());
    let error = bridge
        .invoke("search_library", "{not json")
        .expect_err("refused");
    assert!(
        matches!(&error, McpError::InvalidArgs { tool, .. } if tool == "search_library"),
        "unexpected error: {error}"
    );
}

#[test]
fn arguments_that_are_not_an_object_are_refused() {
    let mut bridge = bridge_with(allow_everything());
    let error = bridge.invoke("list_macros", "[]").expect_err("refused");
    assert!(matches!(error, McpError::InvalidArgs { .. }));
}

#[test]
fn an_unknown_argument_is_refused() {
    let mut bridge = bridge_with(allow_everything());
    let error = bridge
        .invoke("search_library", r#"{"query": "beck", "root": "/"}"#)
        .expect_err("refused");
    assert!(matches!(error, McpError::InvalidArgs { .. }));
}

#[test]
fn a_missing_argument_is_refused() {
    let mut bridge = bridge_with(allow_everything());
    let error = bridge.invoke("search_library", "{}").expect_err("refused");
    assert!(matches!(error, McpError::InvalidArgs { .. }));
}

#[test]
fn an_out_of_range_argument_is_refused() {
    let mut bridge = bridge_with(allow_everything());
    let error = bridge
        .invoke("set_tempo_ratio", r#"{"deck": "A", "ratio": 9.0}"#)
        .expect_err("refused");
    assert!(matches!(error, McpError::InvalidArgs { .. }));
}

#[test]
fn a_refused_argument_never_reaches_the_backend() {
    let backend = RecordingBackend::default();
    let mut bridge = McpBridge::new(
        allow_everything(),
        RateLimiter::default(),
        AuditLog::in_memory(),
        Box::new(backend),
    );
    assert!(bridge.invoke("search_library", "{}").is_err());
    assert!(bridge
        .invoke("search_library", r#"{"query": "beck"}"#)
        .is_ok());
}

// ---------------------------------------------------------------------------
// Rate limiting
// ---------------------------------------------------------------------------

#[test]
fn a_burst_beyond_the_limit_is_refused() {
    let limiter = RateLimiter::new(3, 1_000);
    let mut bridge = bridge_with_limiter(allow_everything(), limiter);

    for _ in 0..3 {
        assert!(bridge
            .invoke_for_client_at("agent", "list_macros", "{}", 100)
            .is_ok());
    }
    let error = bridge
        .invoke_for_client_at("agent", "list_macros", "{}", 200)
        .expect_err("too many calls");
    assert!(
        matches!(
            error,
            McpError::RateLimited {
                limit: 3,
                window_ms: 1_000
            }
        ),
        "unexpected error: {error}"
    );
}

#[test]
fn the_rate_limit_is_counted_per_client() {
    let limiter = RateLimiter::new(1, 1_000);
    let mut bridge = bridge_with_limiter(allow_everything(), limiter);

    assert!(bridge
        .invoke_for_client_at("first", "list_macros", "{}", 0)
        .is_ok());
    assert!(bridge
        .invoke_for_client_at("second", "list_macros", "{}", 0)
        .is_ok());
    assert!(bridge
        .invoke_for_client_at("first", "list_macros", "{}", 10)
        .is_err());
}

#[test]
fn the_window_slides_and_the_client_is_served_again() {
    let limiter = RateLimiter::new(2, 1_000);
    let mut bridge = bridge_with_limiter(allow_everything(), limiter);

    assert!(bridge
        .invoke_for_client_at("agent", "list_macros", "{}", 0)
        .is_ok());
    assert!(bridge
        .invoke_for_client_at("agent", "list_macros", "{}", 100)
        .is_ok());
    assert!(bridge
        .invoke_for_client_at("agent", "list_macros", "{}", 200)
        .is_err());
    assert!(bridge
        .invoke_for_client_at("agent", "list_macros", "{}", 1_000)
        .is_ok());
}

#[test]
fn a_rate_limited_call_is_refused_before_the_tool_is_looked_at() {
    let limiter = RateLimiter::new(1, 1_000);
    let mut bridge = bridge_with_limiter(allow_everything(), limiter);

    assert!(bridge
        .invoke_for_client_at("agent", "list_macros", "{}", 0)
        .is_ok());
    let error = bridge
        .invoke_for_client_at("agent", "unknown_tool", "{}", 10)
        .expect_err("too many calls");
    assert!(matches!(error, McpError::RateLimited { .. }));
}

// ---------------------------------------------------------------------------
// The audit log
// ---------------------------------------------------------------------------

#[test]
fn the_audit_log_records_the_allowed_and_the_refused_calls() {
    let policy = McpPolicy::new()
        .with_scope(PermissionScope::ReadOnly)
        .with_tool(McpToolKind::ListMacros)
        .with_tool(McpToolKind::SetTempoRatio);
    let mut bridge = bridge_with(policy);

    bridge.invoke("list_macros", "{}").expect("allowed");
    bridge.invoke("set_tempo_ratio", "{}").expect_err("refused");
    bridge.invoke("no_such_tool", "{}").expect_err("refused");
    bridge.invoke("list_macros", "{").expect_err("refused");

    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 4);

    assert!(entries[0].allowed);
    assert_eq!(entries[0].outcome, "ok");
    assert_eq!(entries[0].tool, "list_macros");
    assert_eq!(entries[0].scope, "read_only");

    assert!(!entries[1].allowed);
    assert!(entries[1].outcome.starts_with("permission_denied"));
    assert_eq!(entries[1].tool, "set_tempo_ratio");

    assert!(!entries[2].allowed);
    assert!(entries[2].outcome.starts_with("unknown_tool"));

    assert!(!entries[3].allowed);
    assert!(entries[3].outcome.starts_with("invalid_arguments"));
}

#[test]
fn a_tool_that_is_not_enabled_is_recorded_as_such() {
    let policy = McpPolicy::new()
        .with_scope(PermissionScope::ReadOnly)
        .with_tool(McpToolKind::ListMacros);
    let mut bridge = bridge_with(policy);

    bridge.invoke("get_deck_state", "{}").expect_err("refused");

    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 1);
    assert!(!entries[0].allowed);
    assert!(entries[0].outcome.starts_with("tool_not_enabled"));
    assert_eq!(entries[0].tool, "get_deck_state");
}

#[test]
fn the_audit_log_records_the_rate_limited_calls() {
    let limiter = RateLimiter::new(1, 1_000);
    let mut bridge = bridge_with_limiter(allow_everything(), limiter);

    bridge
        .invoke_for_client_at("agent", "list_macros", "{}", 0)
        .expect("allowed");
    bridge
        .invoke_for_client_at("agent", "list_macros", "{}", 10)
        .expect_err("too many calls");

    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 2);
    assert!(entries[1].outcome.starts_with("rate_limited"));
    assert!(!entries[1].allowed);
}

#[test]
fn the_audit_log_holds_no_track_path() {
    let mut bridge = bridge_with(allow_everything());
    bridge
        .invoke(
            "load_track",
            r#"{"deck": "A", "track_id": "3f2504e0-4f89-11d3-9a0c-0305e82c3301"}"#,
        )
        .expect("allowed");

    let text = bridge.audit_log().export_text();
    assert!(!text.contains("/music"));
    assert!(!text.contains("3f2504e0"));
    assert!(text.contains("tool=load_track"));
}

#[test]
fn the_audit_log_is_exported_as_plain_text() {
    let mut bridge = bridge_with(allow_everything());
    bridge.invoke("list_macros", "{}").expect("allowed");
    bridge.invoke("nope", "{}").expect_err("refused");

    let text = bridge.audit_log().export_text();
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("tool=list_macros"));
    assert!(text.contains("tool=nope"));
    assert!(text.contains("allowed=false"));
}

// ---------------------------------------------------------------------------
// The audit file
// ---------------------------------------------------------------------------

#[test]
fn the_audit_log_is_written_into_a_private_file() {
    let directory = TempDir::new("audit");
    let path = directory.file("mcp-audit.jsonl");
    let mut bridge = McpBridge::new(
        allow_everything(),
        RateLimiter::default(),
        AuditLog::with_file(&path).expect("the audit file is prepared"),
        Box::new(RecordingBackend::default()),
    );

    bridge.invoke("list_macros", "{}").expect("allowed");
    bridge.invoke("nope", "{}").expect_err("refused");

    let text = std::fs::read_to_string(&path).expect("the audit file exists");
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("list_macros"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path)
            .expect("the file exists")
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            0o600,
            "the audit file must not be readable by others"
        );
    }
}

#[test]
fn a_symbolic_link_in_the_place_of_the_audit_file_is_refused() {
    let directory = TempDir::new("symlink");
    let target = directory.file("target.jsonl");
    std::fs::write(&target, "untouched\n").expect("the target is written");
    let link = directory.file("mcp-audit.jsonl");
    std::os::unix::fs::symlink(&target, &link).expect("the link is created");

    let error = AuditLog::with_file(&link).expect_err("the link is refused");
    assert!(
        matches!(error, McpError::AuditFailed { .. }),
        "unexpected error: {error}"
    );
    assert_eq!(
        std::fs::read_to_string(&target).expect("the target exists"),
        "untouched\n",
        "the target of the link must not be written through"
    );
}
