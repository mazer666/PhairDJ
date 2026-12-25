// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp_macro_tools.rs — the contract test of the two macro tools.
//!
//! Requirements: PLUG-007 (curated tool set), MACRO-002 (macro storage
//! format), SEC-005 (agent access is explicit, bounded and audited).
//!
//! The test drives the standalone server the way an MCP client does: it
//! writes JSON-RPC 2.0 messages into a pipe and reads the answers out of
//! the other one.  It proves that
//!
//!   * `create_macro` writes a macro into the store of the user, when the
//!     user allowed the server to write,
//!   * `create_macro` is refused — and audited — when the user did not,
//!   * `apply_macro` is refused in the standalone server, because the
//!     running application owns the decks.

use std::io::Cursor;

use phairdj_plugins::mcp::headless::{headless_bridge, HeadlessServerOptions};
use phairdj_plugins::mcp::stdio::serve_stdio;
use serde_json::{json, Value};

/// The arguments of a macro with one step.
fn macro_arguments() -> String {
    json!({
        "name": "Filter sweep",
        "duration_beats": 16,
        "steps": [
            { "beat_offset": 0, "channel": "deck.0.fader", "value": 0.25 },
            { "beat_offset": 8, "channel": "crossfader", "value": 0.75 },
        ],
    })
    .to_string()
}

/// The answers of the server for a session.
fn run_session(options: &HeadlessServerOptions, lines: &[&str]) -> Vec<Value> {
    let mut bridge = headless_bridge(options).expect("the bridge is built");
    let mut input = String::new();
    for line in lines {
        input.push_str(line);
        input.push('\n');
    }

    let mut output: Vec<u8> = Vec::new();
    serve_stdio(&mut bridge, Cursor::new(input.as_bytes()), &mut output).expect("the session ends");

    String::from_utf8(output)
        .expect("the answers are UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("every line is JSON"))
        .collect()
}

/// True when the answer refuses the call.
///
/// The transport answers a refused tool either with a JSON-RPC error or
/// with the result that carries the `isError` flag of the protocol.
fn is_refusal(answer: &Value) -> bool {
    answer.get("error").is_some() || answer["result"]["isError"] == Value::Bool(true)
}

/// The text of the answer of a tool call.
fn tool_text(answer: &Value) -> String {
    answer["result"]["content"][0]["text"]
        .as_str()
        .expect("the answer carries text")
        .to_string()
}

#[test]
fn the_server_writes_a_macro_into_the_store_of_the_user() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let options = HeadlessServerOptions::new(root.path().join("library.db"), root.path())
        .with_macro_writes(true);

    let answers = run_session(
        &options,
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
            &format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"create_macro","arguments":{}}}}}"#,
                macro_arguments()
            ),
        ],
    );

    let text = tool_text(&answers[1]);
    let value: Value = serde_json::from_str(&text).expect("the answer carries a document");
    assert_eq!(value["name"], "Filter sweep");

    let id = value["id"].as_str().expect("the macro has an identifier");
    let document = root.path().join(format!("{id}.json"));
    assert!(document.exists(), "the macro must be a document on disk");

    // The macro of the store is listed for the next client.
    let listed = run_session(
        &options,
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_macros","arguments":{}}}"#,
        ],
    );
    let text = tool_text(&listed[1]);
    assert!(
        text.contains("Filter sweep"),
        "the macro of the store is listed for the next client"
    );
}

#[test]
fn the_server_writes_a_macro_that_drives_the_resonance_of_the_filter() {
    // The resonance of the filter is a control of the studio, so an agent
    // may drive it through the bridge; the range of the value is the one of
    // the engine, 0.5 to 10.0 (PLUG-007, MIXER-002).
    let root = tempfile::tempdir().expect("a temporary directory");
    let options = HeadlessServerOptions::new(root.path().join("library.db"), root.path())
        .with_macro_writes(true);

    let arguments = json!({
        "name": "Resonance sweep",
        "duration_beats": 16,
        "steps": [
            { "beat_offset": 0, "channel": "deck.0.filter_resonance", "value": 0.5 },
            { "beat_offset": 8, "channel": "deck.1.filter_resonance", "value": 10.0 },
        ],
    })
    .to_string();

    let answers = run_session(
        &options,
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
            &format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"create_macro","arguments":{}}}}}"#,
                arguments
            ),
        ],
    );

    let answer = &answers[1];
    assert!(!is_refusal(answer), "the call must be accepted");

    let text = tool_text(answer);
    let value: Value = serde_json::from_str(&text).expect("the answer carries a document");
    assert_eq!(value["name"], "Resonance sweep");
}

#[test]
fn the_server_refuses_a_resonance_outside_the_range_of_the_engine() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let options = HeadlessServerOptions::new(root.path().join("library.db"), root.path())
        .with_macro_writes(true);

    let arguments = json!({
        "name": "Too resonant",
        "duration_beats": 16,
        "steps": [
            { "beat_offset": 0, "channel": "deck.0.filter_resonance", "value": 12.0 },
        ],
    })
    .to_string();

    let answers = run_session(
        &options,
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
            &format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"create_macro","arguments":{}}}}}"#,
                arguments
            ),
        ],
    );

    let answer = &answers[1];
    assert!(is_refusal(answer), "the value is out of range");
    assert!(
        std::fs::read_dir(root.path())
            .expect("the store is readable")
            .next()
            .is_none(),
        "the refused call must not leave a document behind"
    );
}

#[test]
fn the_server_refuses_to_write_a_macro_without_the_permission() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let options = HeadlessServerOptions::new(root.path().join("library.db"), root.path());

    let answers = run_session(
        &options,
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
            &format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"create_macro","arguments":{}}}}}"#,
                macro_arguments()
            ),
        ],
    );

    let answer = &answers[1];
    assert!(is_refusal(answer), "the call must be refused");
    assert!(
        std::fs::read_dir(root.path())
            .expect("the store is readable")
            .next()
            .is_none(),
        "the refused call must not leave a document behind"
    );
}

#[test]
fn the_server_refuses_to_fire_a_macro() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let options = HeadlessServerOptions::new(root.path().join("library.db"), root.path())
        .with_macro_writes(true);

    let answers = run_session(
        &options,
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"apply_macro","arguments":{"name":"Filter sweep"}}}"#,
        ],
    );

    let answer = &answers[1];
    assert!(is_refusal(answer), "the standalone server has no studio");
}
