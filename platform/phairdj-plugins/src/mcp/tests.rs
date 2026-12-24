// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/tests.rs — the tests of the MCP bridge of the plugins crate.
//!
//! Requirements: PLUG-007 (curated tool set), PLUG-008 (rate limit and
//! audit log), SEC-005 (the access of the agent is explicit and audited).

use crate::mcp::arguments::{
    ApplyMacroArguments, CreateMacroArguments, GetDeckStateArguments, ListMacrosArguments,
    LoadTrackArguments, SearchLibraryArguments, SetTempoRatioArguments, TriggerCueArguments,
};

use super::*;

#[test]
fn the_default_limiter_allows_ten_calls_per_second() {
    let limiter = RateLimiter::default();
    assert_eq!(limiter.limit(), DEFAULT_REQUESTS_PER_SECOND);
    assert_eq!(limiter.window_ms(), DEFAULT_RATE_LIMIT_WINDOW_MS);
}

#[test]
fn the_limiter_refuses_the_eleventh_call_inside_the_window() {
    let mut limiter = RateLimiter::new(3, 1_000);
    for second in 0..3 {
        assert!(limiter.check("client", second * 100).is_ok());
    }
    let error = limiter.check("client", 300).expect_err("too many");
    assert!(matches!(error, McpError::RateLimited { limit: 3, .. }));
}

#[test]
fn the_window_slides() {
    let mut limiter = RateLimiter::new(2, 1_000);
    assert!(limiter.check("client", 0).is_ok());
    assert!(limiter.check("client", 100).is_ok());
    assert!(limiter.check("client", 200).is_err());
    // After a second the first calls have left the window.
    assert!(limiter.check("client", 1_000).is_ok());
    assert!(limiter.check("client", 1_100).is_ok());
}

#[test]
fn every_client_has_its_own_window() {
    let mut limiter = RateLimiter::new(1, 1_000);
    assert!(limiter.check("first", 0).is_ok());
    assert!(limiter.check("second", 0).is_ok());
    assert!(limiter.check("first", 10).is_err());
}

#[test]
fn the_error_codes_are_stable() {
    assert_eq!(
        McpError::UnknownTool { name: "x".into() }.code(),
        "unknown_tool"
    );
    assert_eq!(
        McpError::PermissionDenied {
            tool: "x".into(),
            scope: "read_only".into()
        }
        .code(),
        "permission_denied"
    );
    assert_eq!(
        McpError::RateLimited {
            limit: 10,
            window_ms: 1000
        }
        .code(),
        "rate_limited"
    );
    assert_eq!(
        McpError::InvalidArgs {
            tool: "x".into(),
            message: "y".into()
        }
        .code(),
        "invalid_arguments"
    );
}

/// A backend that counts the calls it received.
struct CountingBackend {
    calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl McpBackend for CountingBackend {
    fn search_library(&self, _arguments: &SearchLibraryArguments) -> Result<Value, McpError> {
        self.calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(json!({ "tracks": [] }))
    }

    fn get_deck_state(&self, _arguments: &GetDeckStateArguments) -> Result<Value, McpError> {
        Ok(json!({ "decks": [] }))
    }

    fn load_track(&self, _arguments: &LoadTrackArguments) -> Result<Value, McpError> {
        Ok(json!({ "loaded": false }))
    }

    fn set_tempo_ratio(&self, _arguments: &SetTempoRatioArguments) -> Result<Value, McpError> {
        Ok(json!({ "tempo_ratio": 1.0 }))
    }

    fn trigger_cue(&self, _arguments: &TriggerCueArguments) -> Result<Value, McpError> {
        Ok(json!({ "cue": "play" }))
    }

    fn list_macros(&self, _arguments: &ListMacrosArguments) -> Result<Value, McpError> {
        Ok(json!({ "macros": [] }))
    }

    fn create_macro(&self, _arguments: &CreateMacroArguments) -> Result<Value, McpError> {
        Ok(json!({ "id": "agent-test", "name": "Test" }))
    }

    fn apply_macro(&self, _arguments: &ApplyMacroArguments) -> Result<Value, McpError> {
        Ok(json!({ "status": "replaying" }))
    }
}

/// A new policy takes effect at once, and the bridge keeps its backend.
#[test]
fn the_new_policy_replaces_the_old_one_without_losing_the_backend() {
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let backend = CountingBackend {
        calls: std::sync::Arc::clone(&calls),
    };

    let mut policy = McpPolicy::deny_all();
    policy.enable(McpToolKind::SearchLibrary);

    let mut bridge = McpBridge::new(
        policy,
        RateLimiter::default(),
        AuditLog::in_memory(),
        Box::new(backend),
    );

    let refused = bridge.invoke("search_library", r#"{"query": "beck"}"#);
    assert!(refused.is_err(), "the deny-all policy refuses the tool");
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::Relaxed),
        0,
        "the refused call never reaches the backend"
    );

    let mut granted = McpPolicy::deny_all();
    granted.enable(McpToolKind::SearchLibrary);
    granted.grant(PermissionScope::LibraryRead);
    bridge.set_policy(granted);

    let accepted = bridge.invoke("search_library", r#"{"query": "beck"}"#);
    assert!(accepted.is_ok(), "the new policy admits the tool");
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "the same backend still carries the action out"
    );
    assert!(
        bridge.audit_log().len() >= 2,
        "the history of the calls survives the change of the policy"
    );
}
