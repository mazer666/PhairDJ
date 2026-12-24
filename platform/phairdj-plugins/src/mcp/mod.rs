// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/mod.rs — the MCP bridge of PhairDJ.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents),
//! PLUG-008 (agent tool audit and rate limiting),
//! SEC-005 (agent access is explicit, bounded and audited).
//!
//! The bridge is the envelope around the agent tools.  It owns three
//! things and nothing else:
//!
//!   * the [`McpPolicy`] — the curated tool set of [`tools`] and the
//!     permissions the user granted.  The default policy is empty, so an
//!     unconfigured bridge refuses every call (default-deny, SEC-005
//!     criterion 2),
//!   * the [`RateLimiter`] — at most [`DEFAULT_REQUESTS_PER_SECOND`]
//!     calls per second and client, with a sliding window (PLUG-008
//!     criterion 2),
//!   * the [`AuditLog`] — one entry per call, including the refusals
//!     (SEC-005 criterion 3).
//!
//! The actions themselves are implemented by the host through the
//! [`McpBackend`] trait, because the application owns the library and the
//! audio engine.
//!
//! The bridge itself listens on no socket at all: it is a function that
//! the transport of the host calls.  A host that offers the Model Context
//! Protocol over a local transport therefore inherits the guarantee that
//! no network interface is opened (SEC-005 criterion 4).

use std::collections::{HashMap, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use thiserror::Error;

pub mod arguments;
pub mod audit;
pub mod backend;
pub mod tools;

use crate::mcp::arguments::ToolArguments;
pub use crate::mcp::audit::{AuditEntry, AuditLog};
pub use crate::mcp::backend::McpBackend;
pub use crate::mcp::tools::{McpPolicy, McpToolKind, PermissionScope};

/// The number of calls a client may make per second (PLUG-008).
pub const DEFAULT_REQUESTS_PER_SECOND: usize = 10;

/// The length of the sliding window of the rate limiter, in milliseconds.
pub const DEFAULT_RATE_LIMIT_WINDOW_MS: u64 = 1_000;

/// The client name used when a caller does not name one.
pub const DEFAULT_CLIENT_ID: &str = "default";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Every way in which the bridge can refuse a call.
///
/// The variants are named, because an agent has to be able to tell a
/// refusal it can fix (a wrong argument) from one it cannot (a missing
/// permission).
#[derive(Debug, Error)]
pub enum McpError {
    /// The tool is not part of the curated set.
    #[error("unknown tool '{name}'")]
    UnknownTool {
        /// The name the agent used.
        name: String,
    },

    /// The policy does not grant the scope the tool needs.
    #[error("the tool '{tool}' needs the permission '{scope}', which was not granted")]
    PermissionDenied {
        /// The name of the tool.
        tool: String,
        /// The scope the tool needs.
        scope: String,
    },

    /// The client made more calls than the rate limit allows.
    #[error("the rate limit of {limit} calls per {window_ms} ms was exceeded")]
    RateLimited {
        /// The number of calls allowed inside the window.
        limit: usize,
        /// The length of the window in milliseconds.
        window_ms: u64,
    },

    /// The arguments of the call are malformed.
    #[error("the arguments of '{tool}' are invalid: {message}")]
    InvalidArgs {
        /// The name of the tool.
        tool: String,
        /// What is wrong with the arguments.
        message: String,
    },

    /// The audit log could not be written.
    #[error("the audit log could not be written: {message}")]
    AuditFailed {
        /// What went wrong.
        message: String,
    },

    /// The action behind the tool failed.
    #[error("the tool '{tool}' failed: {message}")]
    Backend {
        /// The name of the tool.
        tool: String,
        /// What went wrong.
        message: String,
    },
}

impl McpError {
    /// A stable, machine-readable name of the refusal.
    pub fn code(&self) -> &'static str {
        match self {
            McpError::UnknownTool { .. } => "unknown_tool",
            McpError::PermissionDenied { .. } => "permission_denied",
            McpError::RateLimited { .. } => "rate_limited",
            McpError::InvalidArgs { .. } => "invalid_arguments",
            McpError::AuditFailed { .. } => "audit_failed",
            McpError::Backend { .. } => "backend_error",
        }
    }

    /// The refusal as a JSON document for the agent.
    pub fn to_json(&self) -> Value {
        json!({
            "error": {
                "code": self.code(),
                "message": self.to_string(),
            }
        })
    }
}

// ---------------------------------------------------------------------------
// Rate limiter
// ---------------------------------------------------------------------------

/// The sliding-window rate limiter of the bridge.
///
/// Every client has its own window.  The window holds the times of the
/// calls that were accepted; a call is refused when the window already
/// holds [`limit`](Self::limit) times inside the last
/// [`window_ms`](Self::window_ms) milliseconds.
#[derive(Debug, Clone)]
pub struct RateLimiter {
    /// The number of calls allowed inside the window.
    limit: usize,
    /// The length of the window in milliseconds.
    window_ms: u64,
    /// The accepted call times, per client.
    clients: HashMap<String, VecDeque<u64>>,
}

impl RateLimiter {
    /// A limiter that allows `limit` calls per `window_ms` milliseconds.
    pub fn new(limit: usize, window_ms: u64) -> Self {
        Self {
            limit,
            window_ms,
            clients: HashMap::new(),
        }
    }

    /// The number of calls allowed inside the window.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The length of the window in milliseconds.
    pub fn window_ms(&self) -> u64 {
        self.window_ms
    }

    /// The number of calls the client has inside the current window.
    pub fn calls_in_window(&self, client_id: &str, now_ms: u64) -> usize {
        let Some(window) = self.clients.get(client_id) else {
            return 0;
        };
        let mut count = 0;
        for call_ms in window {
            if now_ms.saturating_sub(*call_ms) < self.window_ms {
                count += 1;
            }
        }
        count
    }

    /// Count a call of the client and refuse it when it is too many.
    ///
    /// The calls that were refused are not counted, so a client that keeps
    /// hammering the bridge does not push its own window further into the
    /// past.
    pub fn check(&mut self, client_id: &str, now_ms: u64) -> Result<(), McpError> {
        let window = self.clients.entry(client_id.to_string()).or_default();
        while let Some(oldest) = window.front() {
            if now_ms.saturating_sub(*oldest) >= self.window_ms {
                window.pop_front();
            } else {
                break;
            }
        }
        if window.len() >= self.limit {
            return Err(McpError::RateLimited {
                limit: self.limit,
                window_ms: self.window_ms,
            });
        }
        window.push_back(now_ms);
        Ok(())
    }

    /// Forget the calls of a client, for example when it disconnects.
    pub fn forget(&mut self, client_id: &str) {
        self.clients.remove(client_id);
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new(DEFAULT_REQUESTS_PER_SECOND, DEFAULT_RATE_LIMIT_WINDOW_MS)
    }
}

// ---------------------------------------------------------------------------
// The bridge
// ---------------------------------------------------------------------------

/// The MCP bridge of the application.
///
/// The bridge is created with a policy, a rate limiter, an audit log and
/// the backend of the host.  A call goes through five gates, in this
/// order:
///
///   1. the rate limit — every call counts, also the ones that are
///      refused later,
///   2. the curated tool set — an unknown name is refused,
///   3. the policy — a tool that is not enabled, or whose scope was not
///      granted, is refused,
///   4. the arguments — a malformed document is refused before it can
///      reach the backend,
///   5. the backend — the action itself.
///
/// Every call leaves an entry in the audit log, whatever its outcome.
pub struct McpBridge {
    /// The tools the user enabled and the permissions they granted.
    policy: McpPolicy,
    /// The rate limiter of the clients.
    rate_limiter: RateLimiter,
    /// The audit log of the calls.
    audit_log: AuditLog,
    /// The actions behind the tools.
    handler: Box<dyn McpBackend>,
}

impl std::fmt::Debug for McpBridge {
    /// The bridge is printed without its backend: the backend belongs to
    /// the application and may hold the audio engine.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpBridge")
            .field("policy", &self.policy)
            .field("rate_limiter", &self.rate_limiter)
            .field("audit_log", &self.audit_log)
            .finish_non_exhaustive()
    }
}

impl McpBridge {
    /// Build a bridge.
    pub fn new(
        policy: McpPolicy,
        rate_limiter: RateLimiter,
        audit_log: AuditLog,
        handler: Box<dyn McpBackend>,
    ) -> Self {
        Self {
            policy,
            rate_limiter,
            audit_log,
            handler,
        }
    }

    /// The policy of the bridge.
    pub fn policy(&self) -> &McpPolicy {
        &self.policy
    }

    /// The audit log of the bridge.
    pub fn audit_log(&self) -> &AuditLog {
        &self.audit_log
    }

    /// The rate limiter of the bridge.
    pub fn rate_limiter(&self) -> &RateLimiter {
        &self.rate_limiter
    }

    /// Call a tool on behalf of the default client.
    pub fn invoke(&mut self, tool_name: &str, args_json: &str) -> Result<Value, McpError> {
        self.invoke_for_client(DEFAULT_CLIENT_ID, tool_name, args_json)
    }

    /// Call a tool on behalf of a named client.
    ///
    /// The client name is used for the rate limit; every client has its
    /// own window.
    pub fn invoke_for_client(
        &mut self,
        client_id: &str,
        tool_name: &str,
        args_json: &str,
    ) -> Result<Value, McpError> {
        self.invoke_for_client_at(client_id, tool_name, args_json, now_ms())
    }

    /// Call a tool on behalf of a named client at a given time.
    ///
    /// The time is a parameter so that the behaviour of the rate limiter
    /// can be tested without waiting for the wall clock.
    pub fn invoke_for_client_at(
        &mut self,
        client_id: &str,
        tool_name: &str,
        args_json: &str,
        now_ms: u64,
    ) -> Result<Value, McpError> {
        // 1. The rate limit counts every call, also the ones that are
        //    refused later.  A client that floods the bridge is stopped
        //    here, whatever it asks for.
        if let Err(error) = self.rate_limiter.check(client_id, now_ms) {
            self.audit(
                tool_name,
                None,
                false,
                "rate_limited",
                now_ms,
                error.to_string(),
            )?;
            return Err(error);
        }

        // 2. The curated tool set.
        let Some(tool) = McpToolKind::from_name(tool_name) else {
            let error = McpError::UnknownTool {
                name: tool_name.to_string(),
            };
            self.audit(
                tool_name,
                None,
                false,
                "unknown_tool",
                now_ms,
                error.to_string(),
            )?;
            return Err(error);
        };

        // 3. The permissions of the policy.
        if !self.policy.allows(tool) {
            let error = McpError::PermissionDenied {
                tool: tool.name().to_string(),
                scope: tool.scope().name().to_string(),
            };
            let outcome = if self.policy.is_enabled(tool) {
                "permission_denied"
            } else {
                "tool_not_enabled"
            };
            self.audit(
                tool.name(),
                Some(tool.scope().name()),
                false,
                outcome,
                now_ms,
                error.to_string(),
            )?;
            return Err(error);
        }

        // 4. The arguments.
        let arguments = match arguments::parse_arguments(tool, args_json) {
            Ok(arguments) => arguments,
            Err(error) => {
                self.audit(
                    tool.name(),
                    Some(tool.scope().name()),
                    false,
                    "invalid_arguments",
                    now_ms,
                    error.to_string(),
                )?;
                return Err(error);
            }
        };

        // 5. The action behind the tool.  The entry of the call is written
        //    after the action, because the entry carries its outcome.
        let result = self.dispatch(tool, &arguments);
        match result {
            Ok(value) => {
                self.audit(
                    tool.name(),
                    Some(tool.scope().name()),
                    true,
                    "ok",
                    now_ms,
                    String::new(),
                )?;
                Ok(value)
            }
            Err(error) => {
                // The refusal of the backend is reported as it is: the
                // backend names the tool and the reason itself.
                self.audit(
                    tool.name(),
                    Some(tool.scope().name()),
                    true,
                    "failed",
                    now_ms,
                    error.to_string(),
                )?;
                Err(error)
            }
        }
    }

    /// Hand the call to the backend.
    fn dispatch(&self, tool: McpToolKind, arguments: &ToolArguments) -> Result<Value, McpError> {
        match (tool, arguments) {
            (McpToolKind::SearchLibrary, ToolArguments::SearchLibrary(arguments)) => {
                self.handler.search_library(arguments)
            }
            (McpToolKind::GetDeckState, ToolArguments::GetDeckState(arguments)) => {
                self.handler.get_deck_state(arguments)
            }
            (McpToolKind::LoadTrack, ToolArguments::LoadTrack(arguments)) => {
                self.handler.load_track(arguments)
            }
            (McpToolKind::SetTempoRatio, ToolArguments::SetTempoRatio(arguments)) => {
                self.handler.set_tempo_ratio(arguments)
            }
            (McpToolKind::TriggerCue, ToolArguments::TriggerCue(arguments)) => {
                self.handler.trigger_cue(arguments)
            }
            (McpToolKind::ListMacros, ToolArguments::ListMacros(arguments)) => {
                self.handler.list_macros(arguments)
            }
            _ => Err(McpError::Backend {
                tool: tool.name().to_string(),
                message: "the arguments do not belong to the tool".to_string(),
            }),
        }
    }

    /// Write one entry into the audit log.
    ///
    /// The message is appended to the outcome, so that a refusal can be
    /// read without the log file, but it never carries the arguments of
    /// the call: the log holds no track path and no audio content
    /// (PLUG-008 criterion 4).
    fn audit(
        &mut self,
        tool: &str,
        scope: Option<&str>,
        allowed: bool,
        outcome: &str,
        now_ms: u64,
        message: String,
    ) -> Result<(), McpError> {
        let outcome = if message.is_empty() {
            outcome.to_string()
        } else {
            format!("{outcome}: {message}")
        };
        self.audit_log.record(AuditEntry::new(
            now_ms,
            tool,
            scope.unwrap_or("unknown"),
            allowed,
            outcome,
        ))
    }
}

/// The current time in milliseconds since the Unix epoch.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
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
}
