// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp_stdio.rs — the contract test of the MCP stdio transport.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), PLUG-008 (rate
//! limit and audit log), SEC-005 (the agent access is explicit, bounded and
//! audited).
//!
//! The test drives the transport the way an MCP client does: it writes
//! JSON-RPC 2.0 messages into a pipe and reads the answers out of the
//! other one.  It proves that
//!
//!   * the handshake answers with the protocol version and the identity of
//!     the server,
//!   * a notification is never answered,
//!   * `tools/list` carries the curated tool set with its schemas,
//!   * `tools/call` carries out a tool the policy allows,
//!   * `tools/call` refuses a tool the policy forbids, and the refusal
//!     lands in the audit log,
//!   * the rate limit stops a client that floods the bridge,
//!   * a malformed message is answered with the matching JSON-RPC error,
//!   * the standard output carries nothing but JSON-RPC.

use std::io::Cursor;

use phairdj_plugins::mcp::arguments::{
    ApplyMacroArguments, CreateMacroArguments, GetDeckStateArguments, ListMacrosArguments,
    LoadTrackArguments, SearchLibraryArguments, SetCrossfaderCurveArguments,
    SetTempoRatioArguments, TriggerCueArguments,
};
use phairdj_plugins::mcp::audit::AuditLog;
use phairdj_plugins::mcp::backend::McpBackend;
use phairdj_plugins::mcp::stdio::{
    serve_stdio, StdioServer, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR,
    PROTOCOL_VERSION, SERVER_NAME,
};
use phairdj_plugins::mcp::tools::{McpPolicy, McpToolKind, PermissionScope};
use phairdj_plugins::mcp::{McpBridge, McpError, RateLimiter};
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// The backend of the test
// ---------------------------------------------------------------------------

/// A backend that records the calls it received.
#[derive(Clone, Default)]
struct RecordingBackend {
    /// The names of the tools that were called, in order.
    calls: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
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
// The helpers of the test
// ---------------------------------------------------------------------------

/// A bridge with the read-only policy and a generous rate limit.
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

/// The messages of a session, written into the pipe of the server.
fn session(lines: &[&str]) -> String {
    let mut input = String::new();
    for line in lines {
        input.push_str(line);
        input.push('\n');
    }
    input
}

/// The answers of the server, read out of the pipe.
fn answers(input: &str) -> Vec<Value> {
    let mut bridge = bridge_with(McpPolicy::read_only());
    let mut output: Vec<u8> = Vec::new();
    serve_stdio(&mut bridge, Cursor::new(input.as_bytes()), &mut output)
        .expect("the transport serves the session");

    String::from_utf8(output)
        .expect("the answers are UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("every line is JSON"))
        .collect()
}

/// The text of the answer of a tool call.
fn tool_text(answer: &Value) -> String {
    answer["result"]["content"][0]["text"]
        .as_str()
        .expect("the answer carries text")
        .to_string()
}

// ---------------------------------------------------------------------------
// The handshake
// ---------------------------------------------------------------------------

#[test]
fn the_handshake_answers_with_the_protocol_version_and_the_server() {
    let answers = answers(&session(&[
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
    ]));

    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["jsonrpc"], "2.0");
    assert_eq!(answers[0]["id"], 1);
    assert_eq!(answers[0]["result"]["protocolVersion"], PROTOCOL_VERSION);
    assert_eq!(answers[0]["result"]["serverInfo"]["name"], SERVER_NAME);
    assert!(answers[0]["result"]["serverInfo"]["version"].is_string());
    assert!(answers[0]["result"]["capabilities"]["tools"].is_object());
}

#[test]
fn the_notification_of_the_client_is_not_answered() {
    let answers = answers(&session(&[
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#,
    ]));

    assert_eq!(answers.len(), 2, "the notification produced no answer");
    assert_eq!(answers[0]["id"], 1);
    assert_eq!(answers[1]["id"], 2);
}

#[test]
fn an_unknown_notification_is_dropped() {
    let answers = answers(&session(&[
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":9}}"#,
    ]));
    assert!(answers.is_empty(), "the notification produced no answer");
}

#[test]
fn the_ping_is_answered_with_an_empty_result() {
    let answers = answers(&session(&[r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#]));
    assert_eq!(answers[0]["result"], json!({}));
}

// ---------------------------------------------------------------------------
// The tool list
// ---------------------------------------------------------------------------

#[test]
fn the_tool_list_carries_the_curated_set() {
    let answers = answers(&session(&[
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
    ]));

    let tools = answers[0]["result"]["tools"]
        .as_array()
        .expect("the answer carries a list of tools");
    assert_eq!(tools.len(), McpToolKind::ALL.len());

    for (tool, document) in McpToolKind::ALL.iter().zip(tools) {
        assert_eq!(document["name"], tool.name());
        assert_eq!(document["description"], tool.description());
        assert_eq!(document["inputSchema"], tool.input_schema());
    }
}

#[test]
fn the_tool_list_carries_the_arguments_of_every_tool() {
    let answers = answers(&session(&[
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
    ]));
    let tools = answers[0]["result"]["tools"]
        .as_array()
        .expect("the answer carries a list of tools");

    let search = tools
        .iter()
        .find(|tool| tool["name"] == "search_library")
        .expect("the search is listed");
    assert_eq!(search["inputSchema"]["type"], "object");
    assert_eq!(search["inputSchema"]["required"], json!(["query"]));
    assert!(search["inputSchema"]["properties"]["query"].is_object());
}

// ---------------------------------------------------------------------------
// The tool call
// ---------------------------------------------------------------------------

#[test]
fn a_call_of_an_allowed_tool_is_carried_out() {
    let mut bridge = bridge_with(McpPolicy::read_only());
    let mut server = StdioServer::new(&mut bridge);
    server.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);

    let answer = server
        .handle_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_macros","arguments":{"limit":10}}}"#,
        )
        .expect("the call is answered");

    assert_eq!(answer["result"]["isError"], false);
    assert_eq!(answer["result"]["content"][0]["type"], "text");
    assert!(tool_text(&answer).contains("list_macros"));

    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].allowed);
    assert_eq!(entries[0].outcome, "ok");
    assert_eq!(entries[0].tool, "list_macros");
}

#[test]
fn a_call_of_a_forbidden_tool_is_refused_and_audited() {
    let mut bridge = bridge_with(McpPolicy::read_only());
    let mut server = StdioServer::new(&mut bridge);
    server.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);

    let answer = server
        .handle_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"load_track","arguments":{"deck":"A","track_id":"3f2504e0-4f89-11d3-9a0c-0305e82c3301"}}}"#,
        )
        .expect("the call is answered");

    assert_eq!(answer["result"]["isError"], true);
    assert!(tool_text(&answer).contains("transport_control"));

    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 1, "the refusal is audited");
    assert!(!entries[0].allowed);
    assert!(entries[0].outcome.starts_with("permission_denied"));
    assert_eq!(entries[0].tool, "load_track");
    assert_eq!(entries[0].scope, "transport_control");
}

#[test]
fn a_call_of_an_unknown_tool_is_refused_and_audited() {
    let mut bridge = bridge_with(McpPolicy::read_only());
    let mut server = StdioServer::new(&mut bridge);
    server.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);

    let answer = server
        .handle_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"drop_database"}}"#,
        )
        .expect("the call is answered");

    assert_eq!(answer["result"]["isError"], true);
    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].outcome.starts_with("unknown_tool"));
}

#[test]
fn a_call_with_malformed_arguments_is_refused_and_audited() {
    let mut bridge = bridge_with(McpPolicy::read_only());
    let mut server = StdioServer::new(&mut bridge);
    server.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);

    let answer = server
        .handle_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"search_library","arguments":{"query":"beck","root":"/"}}}"#,
        )
        .expect("the call is answered");

    assert_eq!(answer["result"]["isError"], true);
    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].outcome.starts_with("invalid_arguments"));
}

#[test]
fn a_call_without_a_name_is_refused_by_the_protocol() {
    let mut bridge = bridge_with(McpPolicy::read_only());
    let mut server = StdioServer::new(&mut bridge);
    server.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);

    let answer = server
        .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{}}"#)
        .expect("the call is answered");

    assert_eq!(answer["error"]["code"], INVALID_PARAMS);
}

#[test]
fn a_call_before_the_handshake_is_refused() {
    let mut bridge = bridge_with(McpPolicy::read_only());
    let mut server = StdioServer::new(&mut bridge);

    let answer = server
        .handle_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_macros"}}"#,
        )
        .expect("the call is answered");

    assert!(answer["error"]["code"].is_i64());
    assert!(answer.get("result").is_none());
}

#[test]
fn a_call_with_the_read_only_scope_never_reaches_a_transport_tool() {
    let policy = McpPolicy::new()
        .with_scope(PermissionScope::ReadOnly)
        .with_tool(McpToolKind::SetTempoRatio);
    let mut bridge = bridge_with(policy);
    let mut server = StdioServer::new(&mut bridge);
    server.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);

    let answer = server
        .handle_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"set_tempo_ratio","arguments":{"deck":"A","ratio":1.1}}}"#,
        )
        .expect("the call is answered");

    assert_eq!(answer["result"]["isError"], true);
    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 1);
    assert!(!entries[0].allowed);
}

// ---------------------------------------------------------------------------
// The rate limit
// ---------------------------------------------------------------------------

#[test]
fn a_client_that_floods_the_bridge_is_stopped() {
    let mut bridge = bridge_with_limiter(McpPolicy::read_only(), RateLimiter::new(2, 1_000));
    let mut server = StdioServer::new(&mut bridge);
    server.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#);

    for id in 2..=3 {
        let answer = server
            .handle_line(&format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"list_macros"}}}}"#
            ))
            .expect("the call is answered");
        assert_eq!(answer["result"]["isError"], false);
    }

    let answer = server
        .handle_line(
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"list_macros"}}"#,
        )
        .expect("the call is answered");
    assert_eq!(answer["result"]["isError"], true);
    assert!(tool_text(&answer).contains("rate limit"));

    let entries = bridge.audit_log().entries();
    assert_eq!(entries.len(), 3);
    assert!(entries[2].outcome.starts_with("rate_limited"));
    assert!(!entries[2].allowed);
}

// ---------------------------------------------------------------------------
// The malformed messages
// ---------------------------------------------------------------------------

#[test]
fn broken_json_is_answered_with_a_parse_error() {
    let answers = answers(&session(&["{not json"]));
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["error"]["code"], PARSE_ERROR);
    assert_eq!(answers[0]["id"], Value::Null);
}

#[test]
fn a_message_without_the_protocol_version_is_refused() {
    let answers = answers(&session(&[r#"{"id":1,"method":"ping"}"#]));
    assert_eq!(answers[0]["error"]["code"], INVALID_REQUEST);
}

#[test]
fn a_message_that_is_not_an_object_is_refused() {
    let answers = answers(&session(&["[1, 2, 3]"]));
    assert_eq!(answers[0]["error"]["code"], INVALID_REQUEST);
}

#[test]
fn a_message_without_a_method_is_refused() {
    let answers = answers(&session(&[r#"{"jsonrpc":"2.0","id":1}"#]));
    assert_eq!(answers[0]["error"]["code"], INVALID_REQUEST);
}

#[test]
fn an_unknown_method_is_refused() {
    let answers = answers(&session(&[
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/destroy"}"#,
    ]));
    assert_eq!(answers[0]["error"]["code"], METHOD_NOT_FOUND);
}

#[test]
fn a_broken_message_does_not_stop_the_session() {
    let answers = answers(&session(&[
        "{not json",
        r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
    ]));
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[0]["error"]["code"], PARSE_ERROR);
    assert_eq!(answers[1]["result"], json!({}));
}

// ---------------------------------------------------------------------------
// The wire
// ---------------------------------------------------------------------------

#[test]
fn the_standard_output_carries_nothing_but_json_rpc() {
    let mut bridge = bridge_with(McpPolicy::read_only());
    let mut output: Vec<u8> = Vec::new();
    let input = session(&[
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
    ]);

    serve_stdio(&mut bridge, Cursor::new(input.as_bytes()), &mut output)
        .expect("the transport serves the session");

    let text = String::from_utf8(output).expect("the answers are UTF-8");
    assert!(text.ends_with('\n'), "every answer ends with a line break");
    for line in text.lines() {
        let document: Value = serde_json::from_str(line).expect("every line is JSON");
        assert_eq!(document["jsonrpc"], "2.0");
        assert!(document.get("result").is_some() || document.get("error").is_some());
    }
}

#[test]
fn an_empty_line_is_not_answered() {
    let answers = answers(&session(&[
        "",
        "   ",
        r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
    ]));
    assert_eq!(answers.len(), 1);
}
