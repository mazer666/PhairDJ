// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp_stdio_binary.rs — the contract test of the standalone MCP server.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), PLUG-008 (rate
//! limit and audit log), SEC-005 (the agent access is explicit, bounded and
//! audited), SEC-006 (safe mode).
//!
//! The test starts the program as a real process, writes JSON-RPC 2.0
//! messages into its standard input and reads the answers out of its
//! standard output — the way an MCP client does.  It proves that the
//! program
//!
//!   * answers the handshake with the protocol version,
//!   * lists the curated tool set,
//!   * searches the library of the user for real,
//!   * refuses the tools that move the decks, because the standalone
//!     server has no studio,
//!   * writes the audit log of the calls into the file it was given,
//!   * keeps its standard output free of anything but JSON-RPC.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// The helpers of the test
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
            "phairdj-mcp-binary-{label}-{}-{counter}",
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

/// The server that runs as a child process.
struct Server {
    /// The process.
    child: Child,
    /// The standard input of the process.
    input: ChildStdin,
    /// The standard output of the process.
    output: BufReader<ChildStdout>,
}

impl Server {
    /// Start the server with the given paths.
    fn start(directory: &TempDir) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_phairdj-mcp"))
            .arg("--library")
            .arg(directory.file("library.db"))
            .arg("--macros")
            .arg(directory.file("macros"))
            .arg("--audit")
            .arg(directory.file("audit.jsonl"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the server starts");

        let input = child.stdin.take().expect("the standard input is piped");
        let output = BufReader::new(child.stdout.take().expect("the standard output is piped"));
        Self {
            child,
            input,
            output,
        }
    }

    /// Send a message and read the answer.
    fn ask(&mut self, message: &Value) -> Value {
        writeln!(self.input, "{message}").expect("the message is written");
        self.input.flush().expect("the message is flushed");
        self.read()
    }

    /// Send a message and read no answer.
    fn notify(&mut self, message: &Value) {
        writeln!(self.input, "{message}").expect("the message is written");
        self.input.flush().expect("the message is flushed");
    }

    /// Read one answer.
    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output
            .read_line(&mut line)
            .expect("the answer is read");
        serde_json::from_str(line.trim()).expect("the answer is JSON")
    }

    /// Wait for the end of the process.
    fn finish(mut self) -> std::process::ExitStatus {
        drop(self.input);
        self.child.wait().expect("the process ends")
    }
}

/// The library of the user, with one track in it.
fn library_with_one_track(path: &Path) {
    let library = phairdj_library::Library::open(path).expect("the library is created");
    let mut track = phairdj_library::Track::new_from_path("/music/beck/hypocrite.mp3");
    track.title = Some("Hypocrite".to_string());
    track.artist = Some("Beck".to_string());
    track.album = Some("Sea Change".to_string());
    track.bpm = Some(93.0);
    library.insert_track(&track).expect("the track is inserted");
}

// ---------------------------------------------------------------------------
// The session
// ---------------------------------------------------------------------------

#[test]
fn the_standalone_server_answers_a_client_over_the_standard_output() {
    let directory = TempDir::new("session");
    library_with_one_track(&directory.file("library.db"));

    let mut server = Server::start(&directory);

    let handshake = server.ask(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
    }));
    assert_eq!(handshake["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(handshake["result"]["serverInfo"]["name"], "phairdj-mcp");

    server.notify(&json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized",
    }));

    let tools = server.ask(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
    }));
    let listed = tools["result"]["tools"]
        .as_array()
        .expect("the answer carries the tool set");
    assert_eq!(listed.len(), 9);
    assert_eq!(listed[0]["name"], "search_library");
    assert_eq!(listed[6]["name"], "create_macro");
    assert_eq!(listed[7]["name"], "apply_macro");
    assert_eq!(listed[8]["name"], "set_crossfader_curve");

    let search = server.ask(&json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "search_library",
            "arguments": { "query": "hypocrite" },
        },
    }));
    assert_eq!(search["result"]["isError"], false);
    let text = search["result"]["content"][0]["text"]
        .as_str()
        .expect("the answer carries text");
    let rows: Value = serde_json::from_str(text).expect("the text is JSON");
    assert_eq!(rows["count"], 1);
    assert_eq!(rows["tracks"][0]["title"], "Hypocrite");
    assert_eq!(rows["tracks"][0]["artist"], "Beck");

    let status = server.finish();
    assert!(status.success(), "the server ends without an error");
}

#[test]
fn the_standalone_server_refuses_the_tools_that_move_the_decks() {
    let directory = TempDir::new("safe");
    library_with_one_track(&directory.file("library.db"));

    let mut server = Server::start(&directory);
    server.ask(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }));

    let answer = server.ask(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "set_tempo_ratio",
            "arguments": { "deck": "A", "ratio": 1.25 },
        },
    }));

    assert_eq!(answer["result"]["isError"], true);
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .expect("the answer carries text");
    assert!(
        text.contains("transport_control"),
        "the refusal names the missing permission: {text}"
    );

    server.finish();
}

#[test]
fn the_standalone_server_writes_its_audit_log() {
    let directory = TempDir::new("audit");
    library_with_one_track(&directory.file("library.db"));

    let mut server = Server::start(&directory);
    server.ask(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }));
    server.ask(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "search_library",
            "arguments": { "query": "hypocrite" },
        },
    }));
    server.ask(&json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "load_track",
            "arguments": {
                "deck": "A",
                "track_id": "3f2504e0-4f89-11d3-9a0c-0305e82c3301",
            },
        },
    }));
    server.finish();

    let text = std::fs::read_to_string(directory.file("audit.jsonl")).expect("the log exists");
    let entries: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("every line is JSON"))
        .collect();

    assert_eq!(entries.len(), 2, "every call is recorded");
    assert!(entries[0]["allowed"].as_bool().expect("a flag"));
    assert_eq!(entries[0]["tool"], "search_library");
    assert_eq!(entries[1]["tool"], "load_track");
    assert!(!entries[1]["allowed"].as_bool().expect("a flag"));
    assert!(!text.contains("/music"), "the log holds no track path");
}

#[test]
fn the_standalone_server_refuses_a_broken_message_without_stopping() {
    let directory = TempDir::new("broken");

    let mut server = Server::start(&directory);
    writeln!(server.input, "{{not json").expect("the broken message is written");
    server.input.flush().expect("the message is flushed");

    let answer = server.read();
    assert_eq!(answer["error"]["code"], -32700);

    let handshake = server.ask(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }));
    assert_eq!(handshake["result"]["protocolVersion"], "2024-11-05");

    server.finish();
}
