// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! stdio_tests.rs — the tests of the MCP stdio transport.
//
//! Requirements: PLUG-007 (MCP bridge for external agents), PLUG-008 (rate
//! limit and audit log), SEC-005 (the agent access is explicit, bounded and
//! audited).
//
//! The tests live in their own file: the transport itself is short, and the
//! tests would otherwise push it past the length the repository asks for
//! (CODE-001).

use super::*;
use crate::mcp::audit::AuditLog;
use crate::mcp::tools::{McpPolicy, PermissionScope};
use crate::mcp::{McpBackend, McpError, RateLimiter};

/// A backend that answers with empty lists.
///
/// The tests of the transport look at the protocol, not at the tools;
/// the tools themselves are covered by the tests of the bridge.
struct EmptyBackend;

impl McpBackend for EmptyBackend {
    fn search_library(
        &self,
        _arguments: &crate::mcp::arguments::SearchLibraryArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "count": 0, "tracks": [] }))
    }

    fn get_deck_state(
        &self,
        _arguments: &crate::mcp::arguments::GetDeckStateArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "decks": [] }))
    }

    fn load_track(
        &self,
        _arguments: &crate::mcp::arguments::LoadTrackArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "loaded": false }))
    }

    fn set_tempo_ratio(
        &self,
        _arguments: &crate::mcp::arguments::SetTempoRatioArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "tempo_ratio": 1.0 }))
    }

    fn trigger_cue(
        &self,
        _arguments: &crate::mcp::arguments::TriggerCueArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "cue": "play" }))
    }

    fn list_macros(
        &self,
        _arguments: &crate::mcp::arguments::ListMacrosArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "count": 0, "macros": [] }))
    }

    fn create_macro(
        &self,
        _arguments: &crate::mcp::arguments::CreateMacroArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "id": "agent-test", "name": "Test" }))
    }

    fn apply_macro(
        &self,
        _arguments: &crate::mcp::arguments::ApplyMacroArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "status": "replaying" }))
    }

    fn set_crossfader_curve(
        &self,
        _arguments: &crate::mcp::arguments::SetCrossfaderCurveArguments,
    ) -> Result<Value, McpError> {
        Ok(json!({ "curve": "constant_power" }))
    }
}

/// The answer of a request, read from the document.
fn result_of(message: &Value) -> &Value {
    message.get("result").expect("the answer carries a result")
}

/// The error code of an answer, read from the document.
fn error_code_of(message: &Value) -> i64 {
    message
        .get("error")
        .and_then(|error| error.get("code"))
        .and_then(Value::as_i64)
        .expect("the answer carries an error code")
}

/// A bridge that allows the read-only tools.
fn bridge() -> McpBridge {
    McpBridge::new(
        McpPolicy::read_only(),
        RateLimiter::default(),
        AuditLog::in_memory(),
        Box::new(EmptyBackend),
    )
}

#[test]
fn the_handshake_names_the_protocol_and_the_server() {
    let mut bridge = bridge();
    let mut server = StdioServer::new(&mut bridge);
    let answer = server
        .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#)
        .expect("the handshake is answered");

    let result = result_of(&answer);
    assert_eq!(result["protocolVersion"], PROTOCOL_VERSION);
    assert_eq!(result["serverInfo"]["name"], SERVER_NAME);
    assert!(result["capabilities"]["tools"].is_object());
    assert!(server.is_initialized());
}

#[test]
fn a_notification_is_not_answered() {
    let mut bridge = bridge();
    let mut server = StdioServer::new(&mut bridge);
    assert!(server
        .handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
        .is_none());
}

#[test]
fn broken_json_is_answered_with_a_parse_error() {
    let mut bridge = bridge();
    let mut server = StdioServer::new(&mut bridge);
    let answer = server
        .handle_line("{not json")
        .expect("the broken message is answered");
    assert_eq!(error_code_of(&answer), PARSE_ERROR);
    assert_eq!(answer["id"], Value::Null);
}

#[test]
fn a_message_without_the_protocol_version_is_refused() {
    let mut bridge = bridge();
    let mut server = StdioServer::new(&mut bridge);
    let answer = server
        .handle_line(r#"{"id":7,"method":"ping"}"#)
        .expect("the message is answered");
    assert_eq!(error_code_of(&answer), INVALID_REQUEST);
    assert_eq!(answer["id"], 7);
}

#[test]
fn an_unknown_method_is_refused() {
    let mut bridge = bridge();
    let mut server = StdioServer::new(&mut bridge);
    let answer = server
        .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/destroy"}"#)
        .expect("the message is answered");
    assert_eq!(error_code_of(&answer), METHOD_NOT_FOUND);
}

#[test]
fn the_tool_list_carries_the_curated_set() {
    let mut bridge = bridge();
    let mut server = StdioServer::new(&mut bridge);
    let answer = server
        .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
        .expect("the message is answered");
    let tools = result_of(&answer)["tools"]
        .as_array()
        .expect("a list of tools");
    assert_eq!(tools.len(), McpToolKind::ALL.len());
    assert_eq!(tools[0]["name"], "search_library");
    assert!(tools[0]["inputSchema"].is_object());
}

#[test]
fn a_call_without_a_name_is_refused() {
    let mut bridge = bridge();
    let mut server = StdioServer::new(&mut bridge);
    server.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);
    let answer = server
        .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{}}"#)
        .expect("the message is answered");
    assert_eq!(error_code_of(&answer), INVALID_PARAMS);
}

#[test]
fn the_ping_is_answered_with_an_empty_result() {
    let mut bridge = bridge();
    let mut server = StdioServer::new(&mut bridge);
    let answer = server
        .handle_line(r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#)
        .expect("the message is answered");
    assert_eq!(result_of(&answer), &json!({}));
}

#[test]
fn the_scope_of_a_tool_is_part_of_its_policy() {
    let policy = McpPolicy::read_only();
    assert!(policy.allows(McpToolKind::SearchLibrary));
    assert!(!policy.allows(McpToolKind::LoadTrack));
    assert_eq!(
        McpToolKind::LoadTrack.scope(),
        PermissionScope::TransportControl
    );
}
