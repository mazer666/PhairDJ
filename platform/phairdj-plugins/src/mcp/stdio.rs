// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! stdio.rs — the MCP stdio server: JSON-RPC 2.0 over standard input and
//! standard output.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), PLUG-008 (rate
//! limit and audit log), SEC-005 (the agent access is explicit, bounded and
//! audited).
//!
//! The transport is a line protocol: one JSON-RPC 2.0 message per line,
//! written back as one JSON-RPC 2.0 message per line.  It opens no socket
//! and no network interface (SEC-005 criterion 4): the client is a process
//! that inherited the standard input and the standard output of the server.
//!
//! The transport knows nothing about the tools themselves.  Every call goes
//! through the [`McpBridge`], and the bridge keeps the guarantees that
//! matter:
//!
//!   * the curated tool set — an unknown name is refused,
//!   * the policy — a tool whose scope was not granted is refused; the
//!     safe mode is the read-only policy, in which the tools that move the
//!     decks stay out of reach,
//!   * the rate limit — ten calls per second and client,
//!   * the audit log — one entry per call, also for the refusals.
//!
//! The standard output carries nothing but JSON-RPC.  Diagnostics belong on
//! the standard error, because a client that reads a stray line as a
//! message would lose the session.

use std::io::{BufRead, Write};

use serde_json::{json, Map, Value};
use thiserror::Error;

use crate::mcp::tools::McpToolKind;
use crate::mcp::McpBridge;

// ---------------------------------------------------------------------------
// Protocol constants
// ---------------------------------------------------------------------------

/// The version of the Model Context Protocol this server speaks.
pub const PROTOCOL_VERSION: &str = "2024-11-05";

/// The name the server introduces itself with.
pub const SERVER_NAME: &str = "phairdj-mcp";

/// The version of the server, taken from the manifest of the crate.
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The name of the client of the stdio transport.
///
/// Every connection is one client, and every client has its own window in
/// the rate limiter (PLUG-008 criterion 2).
pub const STDIO_CLIENT_ID: &str = "stdio";

/// The JSON-RPC error code of a message that is not valid JSON.
pub const PARSE_ERROR: i64 = -32700;

/// The JSON-RPC error code of a message that is not a valid request.
pub const INVALID_REQUEST: i64 = -32600;

/// The JSON-RPC error code of a method the server does not know.
pub const METHOD_NOT_FOUND: i64 = -32601;

/// The JSON-RPC error code of the parameters of a known method.
pub const INVALID_PARAMS: i64 = -32602;

/// The JSON-RPC error code of a failure inside the server.
pub const INTERNAL_ERROR: i64 = -32603;

/// The JSON-RPC error code of a call that arrives before the handshake.
pub const SERVER_NOT_INITIALIZED: i64 = -32002;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Everything that can stop the transport.
///
/// The failures of the tools themselves are not errors of the transport:
/// they are answers of the bridge and are reported as a result with
/// `isError`, as the Model Context Protocol asks for.
#[derive(Debug, Error)]
pub enum StdioError {
    /// The standard input or the standard output failed.
    #[error("the transport failed: {message}")]
    Transport {
        /// What went wrong.
        message: String,
    },

    /// The bridge refused a call.
    #[error(transparent)]
    Bridge(#[from] crate::mcp::McpError),

    /// A message could not be written as JSON.
    #[error("the answer could not be serialised: {message}")]
    Serialisation {
        /// What went wrong.
        message: String,
    },
}

impl From<std::io::Error> for StdioError {
    fn from(error: std::io::Error) -> Self {
        StdioError::Transport {
            message: error.to_string(),
        }
    }
}

impl From<serde_json::Error> for StdioError {
    fn from(error: serde_json::Error) -> Self {
        StdioError::Serialisation {
            message: error.to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// The error of a message
// ---------------------------------------------------------------------------

/// A JSON-RPC 2.0 error, as it goes back to the client.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonRpcError {
    /// The numeric code of the error.
    pub code: i64,
    /// The message the client reads.
    pub message: String,
    /// The additional information, when there is any.
    pub data: Option<Value>,
}

impl JsonRpcError {
    /// The message was not valid JSON.
    pub fn parse_error(message: impl Into<String>) -> Self {
        Self {
            code: PARSE_ERROR,
            message: message.into(),
            data: None,
        }
    }

    /// The message was not a valid request.
    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self {
            code: INVALID_REQUEST,
            message: message.into(),
            data: None,
        }
    }

    /// The server does not know the method.
    pub fn method_not_found(method: &str) -> Self {
        Self {
            code: METHOD_NOT_FOUND,
            message: format!("the method '{method}' is not known"),
            data: None,
        }
    }

    /// The parameters of the method are wrong.
    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self {
            code: INVALID_PARAMS,
            message: message.into(),
            data: None,
        }
    }

    /// The call arrived before the handshake.
    pub fn not_initialized() -> Self {
        Self {
            code: SERVER_NOT_INITIALIZED,
            message: "the session was not initialized; send 'initialize' first".to_string(),
            data: None,
        }
    }

    /// The error as the JSON document of a JSON-RPC answer.
    pub fn to_json(&self) -> Value {
        let mut error = Map::new();
        error.insert("code".to_string(), json!(self.code));
        error.insert("message".to_string(), json!(self.message));
        if let Some(data) = &self.data {
            error.insert("data".to_string(), data.clone());
        }
        Value::Object(error)
    }
}

// ---------------------------------------------------------------------------
// The server
// ---------------------------------------------------------------------------

/// The MCP server of the standard input and the standard output.
///
/// The server owns no state of its own beyond the handshake: the tools,
/// the permissions, the rate limit and the audit log live in the bridge.
pub struct StdioServer<'a> {
    /// The bridge the calls go through.
    bridge: &'a mut McpBridge,
    /// The name of the client, used for the rate limit.
    client_id: String,
    /// True once the client asked for the handshake.
    initialized: bool,
}

impl<'a> StdioServer<'a> {
    /// Build a server around a bridge.
    pub fn new(bridge: &'a mut McpBridge) -> Self {
        Self {
            bridge,
            client_id: STDIO_CLIENT_ID.to_string(),
            initialized: false,
        }
    }

    /// Give the client a name.
    ///
    /// The name is the key of the window of the rate limiter, so every
    /// client of the bridge has its own budget.
    pub fn with_client_id(mut self, client_id: impl Into<String>) -> Self {
        self.client_id = client_id.into();
        self
    }

    /// The name of the client.
    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    /// True once the client asked for the handshake.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Handle one line of the standard input.
    ///
    /// The answer is `None` when the line carried a notification: a
    /// notification is never answered (JSON-RPC 2.0).
    pub fn handle_line(&mut self, line: &str) -> Option<Value> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        match serde_json::from_str::<Value>(trimmed) {
            Ok(message) => self.handle_message(&message),
            Err(error) => Some(error_answer(
                Value::Null,
                &JsonRpcError::parse_error(format!("the message is not valid JSON: {error}")),
            )),
        }
    }

    /// Handle one message of the standard input.
    ///
    /// The answer is `None` when the message carried a notification.
    pub fn handle_message(&mut self, message: &Value) -> Option<Value> {
        let Some(object) = message.as_object() else {
            return Some(error_answer(
                Value::Null,
                &JsonRpcError::invalid_request("a message must be a JSON object"),
            ));
        };

        // The protocol version is checked first: a message that does not
        // speak JSON-RPC 2.0 is not a request of this transport.
        match object.get("jsonrpc").and_then(Value::as_str) {
            Some("2.0") => {}
            Some(other) => {
                return Some(error_answer(
                    identifier(object),
                    &JsonRpcError::invalid_request(format!(
                        "the protocol version '{other}' is not supported"
                    )),
                ));
            }
            None => {
                return Some(error_answer(
                    identifier(object),
                    &JsonRpcError::invalid_request(
                        "the message does not carry the protocol version",
                    ),
                ));
            }
        }

        let Some(method) = object.get("method").and_then(Value::as_str) else {
            return Some(error_answer(
                identifier(object),
                &JsonRpcError::invalid_request("the message does not carry a method"),
            ));
        };

        // A message without an identifier is a notification and is never
        // answered; a message with one is a request and always is.
        let identifier = object.get("id").cloned();
        let is_request = identifier.is_some();
        if let Some(value) = &identifier {
            if !(value.is_string() || value.is_number() || value.is_null()) {
                return Some(error_answer(
                    Value::Null,
                    &JsonRpcError::invalid_request(
                        "the identifier must be a string, a number or null",
                    ),
                ));
            }
        }

        let params = object.get("params").cloned().unwrap_or(Value::Null);

        match self.dispatch(method, &params) {
            Ok(result) => {
                if is_request {
                    Some(result_answer(identifier.unwrap_or(Value::Null), result))
                } else {
                    None
                }
            }
            Err(error) => {
                if is_request {
                    Some(error_answer(identifier.unwrap_or(Value::Null), &error))
                } else {
                    // A notification that fails is dropped: the client
                    // cannot read an answer it did not ask for.
                    None
                }
            }
        }
    }

    /// Carry out one method.
    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, JsonRpcError> {
        match method {
            "initialize" => {
                self.initialized = true;
                Ok(initialize_result())
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(tools_list_result()),
            "tools/call" => {
                if !self.initialized {
                    return Err(JsonRpcError::not_initialized());
                }
                self.call_tool(params)
            }
            "notifications/initialized" => {
                // The client confirms the handshake.  The server accepts
                // the notification and answers nothing.
                self.initialized = true;
                Ok(json!({}))
            }
            other if other.starts_with("notifications/") => {
                // An unknown notification is ignored, as JSON-RPC asks for.
                Ok(json!({}))
            }
            other => Err(JsonRpcError::method_not_found(other)),
        }
    }

    /// Carry out one tool call.
    fn call_tool(&mut self, params: &Value) -> Result<Value, JsonRpcError> {
        let Some(object) = params.as_object() else {
            return Err(JsonRpcError::invalid_params(
                "the parameters of 'tools/call' must be an object",
            ));
        };
        let Some(name) = object.get("name").and_then(Value::as_str) else {
            return Err(JsonRpcError::invalid_params(
                "the parameters of 'tools/call' must carry the name of the tool",
            ));
        };
        let arguments = match object.get("arguments") {
            None | Some(Value::Null) => "{}".to_string(),
            Some(value) if value.is_object() => value.to_string(),
            Some(_) => {
                return Err(JsonRpcError::invalid_params(
                    "the arguments of the tool must be an object",
                ));
            }
        };

        // The bridge owns the gates: the rate limit, the curated set, the
        // permissions of the policy, the arguments and the audit log.  A
        // refusal is an answer of the tool, not a failure of the
        // transport, so it is reported with `isError`.
        match self
            .bridge
            .invoke_for_client(&self.client_id, name, &arguments)
        {
            Ok(value) => Ok(tool_result(&value, false)),
            Err(error) => Ok(tool_result_text(&error.to_string(), true)),
        }
    }

    /// Read the standard input and write the standard output until the
    /// input ends.
    pub fn serve<R: BufRead, W: Write>(
        &mut self,
        reader: R,
        mut writer: W,
    ) -> Result<(), StdioError> {
        for line in reader.lines() {
            let line = line?;
            let Some(response) = self.handle_line(&line) else {
                continue;
            };
            let mut text = serde_json::to_string(&response)?;
            text.push('\n');
            writer.write_all(text.as_bytes())?;
            writer.flush()?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// The free function of the transport
// ---------------------------------------------------------------------------

/// Serve the Model Context Protocol over the standard input and output.
///
/// The loop reads one JSON-RPC 2.0 message per line and writes one answer
/// per line.  A message that is not valid JSON, not a valid request or
/// names a method the server does not know is answered with the matching
/// JSON-RPC error; a notification is never answered.
pub fn serve_stdio<R: BufRead, W: Write>(
    bridge: &mut McpBridge,
    reader: R,
    writer: W,
) -> Result<(), StdioError> {
    StdioServer::new(bridge).serve(reader, writer)
}

// ---------------------------------------------------------------------------
// The answers
// ---------------------------------------------------------------------------

/// The answer of the handshake.
fn initialize_result() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": {
            "tools": {},
        },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": SERVER_VERSION,
        },
    })
}

/// The answer of `tools/list`: the curated tool set of the bridge.
fn tools_list_result() -> Value {
    let tools: Vec<Value> = McpToolKind::ALL
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name(),
                "description": tool.description(),
                "inputSchema": tool.input_schema(),
            })
        })
        .collect();
    json!({ "tools": tools })
}

/// The answer of a tool call that succeeded.
fn tool_result(value: &Value, is_error: bool) -> Value {
    let text = serde_json::to_string(value).unwrap_or_else(|_| value.to_string());
    tool_result_text(&text, is_error)
}

/// The answer of a tool call, with the text the agent reads.
fn tool_result_text(text: &str, is_error: bool) -> Value {
    json!({
        "content": [
            {
                "type": "text",
                "text": text,
            }
        ],
        "isError": is_error,
    })
}

/// The answer of a request, with its result.
fn result_answer(identifier: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": identifier,
        "result": result,
    })
}

/// The answer of a request that failed, with its error.
fn error_answer(identifier: Value, error: &JsonRpcError) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": identifier,
        "error": error.to_json(),
    })
}

/// The identifier of a message, or `null` when it carries none.
fn identifier(object: &Map<String, Value>) -> Value {
    object.get("id").cloned().unwrap_or(Value::Null)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
#[path = "stdio_tests.rs"]
mod tests;
