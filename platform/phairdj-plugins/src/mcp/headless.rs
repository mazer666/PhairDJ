// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! headless.rs — the standalone agent server of PhairDJ.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), SEC-005 (the
//! agent access is explicit, bounded and audited), SEC-006 (safe mode).
//!
//! The desktop application owns the decks, the engine and the window.  An
//! external agent that wants to talk to PhairDJ usually cannot reach that
//! process — it is not the agent's parent, and the application is a window,
//! not a server.  This module is the second door: a small process that
//! speaks the Model Context Protocol over its standard input and its
//! standard output, so that any MCP client can start it and talk to it.
//!
//! The standalone server is read-only.  It offers the two things a process
//! outside the application can reach on its own:
//!
//!   * the library of the user — the search of the SQLite store,
//!   * the macros of the user — the documents of the macro store.
//!
//! The tools that move the decks are not reachable: the running
//! application owns them, and a second owner of the decks would be a
//! second source of truth (SEC-006 criterion 2).  The safe mode of the
//! server is therefore the read-only policy of the bridge: the calls to
//! the transport tools are refused and the refusal lands in the audit log.
//!
//! The server opens no socket and no network interface (SEC-005 criterion
//! 4).  The client is a process that inherited the standard input and the
//! standard output of the server.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::mcp::arguments::{
    ApplyMacroArguments, CreateMacroArguments, GetDeckStateArguments, ListMacrosArguments,
    LoadTrackArguments, SearchLibraryArguments, SetCrossfaderCurveArguments,
    SetTempoRatioArguments, TriggerCueArguments,
};
use crate::mcp::audit::AuditLog;
use crate::mcp::backend::McpBackend;
use crate::mcp::macro_documents;
use crate::mcp::stdio::{StdioError, StdioServer};
use crate::mcp::tools::{McpPolicy, PermissionScope};
use crate::mcp::{McpBridge, McpError, RateLimiter};

/// The name of the audit file of the standalone server.
///
/// The file has its own name, because the application and the standalone
/// server are two processes that write into the same directory: their
/// entries stay apart, and neither of them can lose the entries of the
/// other.
pub const HEADLESS_AUDIT_FILE: &str = "mcp_audit_stdio.jsonl";

// ---------------------------------------------------------------------------
// The backend
// ---------------------------------------------------------------------------

/// The backend of the standalone server.
///
/// The backend reads the two stores the user owns — the library and the
/// macro store — and refuses the tools that belong to the running
/// application.
pub struct HeadlessBackend {
    /// The database of the library.
    library_path: PathBuf,
    /// The directory of the macro documents.
    macro_root: PathBuf,
    /// True when the server may write into the macro store.
    ///
    /// The flag is off by default: a server that writes into the store of
    /// the user changes the data of the user, and that needs the explicit
    /// act of the user (SEC-005 criterion 1).
    allow_macro_writes: bool,
}

impl HeadlessBackend {
    /// Build a backend around the two stores of the user.
    pub fn new(library_path: impl Into<PathBuf>, macro_root: impl Into<PathBuf>) -> Self {
        Self {
            library_path: library_path.into(),
            macro_root: macro_root.into(),
            allow_macro_writes: false,
        }
    }

    /// Let the server write into the macro store.
    pub fn with_macro_writes(mut self, allow: bool) -> Self {
        self.allow_macro_writes = allow;
        self
    }

    /// The database of the library.
    pub fn library_path(&self) -> &Path {
        &self.library_path
    }

    /// The directory of the macro documents.
    pub fn macro_root(&self) -> &Path {
        &self.macro_root
    }
}

impl std::fmt::Debug for HeadlessBackend {
    /// The backend is printed with its paths and without its content.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HeadlessBackend")
            .field("library_path", &self.library_path)
            .field("macro_root", &self.macro_root)
            .finish()
    }
}

impl McpBackend for HeadlessBackend {
    fn search_library(&self, arguments: &SearchLibraryArguments) -> Result<Value, McpError> {
        let library = phairdj_library::Library::open(&self.library_path)
            .map_err(|error| backend_error("search_library", error.to_string()))?;

        let query = phairdj_library::Query {
            text: Some(arguments.query.clone()),
            limit: Some(arguments.limit),
            ..Default::default()
        };
        let tracks = library
            .search(&query)
            .map_err(|error| backend_error("search_library", error.to_string()))?;

        // The path of a track stays in the library: the agent receives the
        // metadata, not the file system of the user (PLUG-008 criterion 4).
        let rows: Vec<Value> = tracks
            .iter()
            .map(|track| {
                json!({
                    "id": track.id.to_string(),
                    "title": track.title,
                    "artist": track.artist,
                    "album": track.album,
                    "bpm": track.bpm,
                    "key": track.key,
                    "duration_ms": track.duration_ms,
                })
            })
            .collect();

        Ok(json!({ "count": rows.len(), "tracks": rows }))
    }

    fn get_deck_state(&self, _arguments: &GetDeckStateArguments) -> Result<Value, McpError> {
        Err(no_studio("get_deck_state"))
    }

    fn load_track(&self, _arguments: &LoadTrackArguments) -> Result<Value, McpError> {
        Err(no_studio("load_track"))
    }

    fn set_tempo_ratio(&self, _arguments: &SetTempoRatioArguments) -> Result<Value, McpError> {
        Err(no_studio("set_tempo_ratio"))
    }

    fn trigger_cue(&self, _arguments: &TriggerCueArguments) -> Result<Value, McpError> {
        Err(no_studio("trigger_cue"))
    }

    fn list_macros(&self, arguments: &ListMacrosArguments) -> Result<Value, McpError> {
        let store = phairdj_macros::MacroStore::new(&self.macro_root)
            .map_err(|error| backend_error("list_macros", error.to_string()))?;
        let summaries = store
            .list()
            .map_err(|error| backend_error("list_macros", error.to_string()))?;

        let rows: Vec<Value> = summaries
            .iter()
            .take(arguments.limit as usize)
            .map(|summary| {
                json!({
                    "id": summary.id,
                    "name": summary.name,
                    "duration_bars": summary.duration_bars,
                    "event_count": summary.event_count,
                })
            })
            .collect();

        Ok(json!({ "count": rows.len(), "macros": rows }))
    }

    fn create_macro(&self, arguments: &CreateMacroArguments) -> Result<Value, McpError> {
        if !self.allow_macro_writes {
            return Err(backend_error(
                "create_macro",
                "the standalone server does not write macros; start it with \
                 --allow-macro-writes"
                    .to_string(),
            ));
        }

        let store = phairdj_macros::MacroStore::new(&self.macro_root)
            .map_err(|error| backend_error("create_macro", error.to_string()))?;
        let macro_ = macro_documents::save_agent_macro(&store, arguments)?;

        Ok(json!({
            "id": macro_.id,
            "name": macro_.name,
            "duration_bars": macro_.duration_bars(),
            "event_count": macro_.event_count(),
        }))
    }

    fn apply_macro(&self, _arguments: &ApplyMacroArguments) -> Result<Value, McpError> {
        // The standalone server owns no studio: the replay belongs to the
        // running application, which owns the decks and the engine
        // (SEC-006 criterion 2).
        Err(no_studio("apply_macro"))
    }

    fn set_crossfader_curve(
        &self,
        _arguments: &SetCrossfaderCurveArguments,
    ) -> Result<Value, McpError> {
        // The standalone server owns no studio: the mixer of the running
        // application owns the curve of the crossfader (SEC-006 criterion 2).
        Err(no_studio("set_crossfader_curve"))
    }
}

/// The refusal of a tool that belongs to the running application.
fn no_studio(tool: &str) -> McpError {
    McpError::Backend {
        tool: tool.to_string(),
        message: "the standalone server has no studio; the running application owns the decks"
            .to_string(),
    }
}

/// The error of a tool whose action failed.
fn backend_error(tool: &str, message: String) -> McpError {
    McpError::Backend {
        tool: tool.to_string(),
        message,
    }
}

// ---------------------------------------------------------------------------
// The standalone server
// ---------------------------------------------------------------------------

/// How the standalone server is set up.
#[derive(Debug, Clone)]
pub struct HeadlessServerOptions {
    /// The database of the library.
    pub library_path: PathBuf,
    /// The directory of the macro documents.
    pub macro_root: PathBuf,
    /// The file the audit log is written into; `None` keeps the log in
    /// the memory of the session.
    pub audit_path: Option<PathBuf>,
    /// The name of the client, used for the rate limit.
    pub client_id: String,
    /// True when the server may write macros into the store of the user.
    ///
    /// The flag is off by default: writing changes the data of the user,
    /// and that needs the explicit act of the user (SEC-005 criterion 1).
    pub allow_macro_writes: bool,
}

impl HeadlessServerOptions {
    /// The options of a server that reads the two stores of the user.
    pub fn new(library_path: impl Into<PathBuf>, macro_root: impl Into<PathBuf>) -> Self {
        Self {
            library_path: library_path.into(),
            macro_root: macro_root.into(),
            audit_path: None,
            client_id: crate::mcp::stdio::STDIO_CLIENT_ID.to_string(),
            allow_macro_writes: false,
        }
    }

    /// Let the server write macros into the store of the user.
    pub fn with_macro_writes(mut self, allow: bool) -> Self {
        self.allow_macro_writes = allow;
        self
    }

    /// Write the audit log into a file.
    pub fn with_audit_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.audit_path = Some(path.into());
        self
    }

    /// Give the client a name.
    pub fn with_client_id(mut self, client_id: impl Into<String>) -> Self {
        self.client_id = client_id.into();
        self
    }
}

/// Build the bridge of the standalone server.
///
/// The bridge is read-only by default: the policy grants the read-only
/// scopes, so the tools that move the decks are refused and audited
/// (SEC-006).  A server that was told to write macros gets the permission
/// to write them — and only them: the decks stay out of reach.
pub fn headless_bridge(options: &HeadlessServerOptions) -> Result<McpBridge, McpError> {
    let audit_log = match &options.audit_path {
        Some(path) => AuditLog::with_file(path)?,
        None => AuditLog::in_memory(),
    };

    let backend = HeadlessBackend::new(&options.library_path, &options.macro_root)
        .with_macro_writes(options.allow_macro_writes);

    let mut policy = McpPolicy::read_only();
    if options.allow_macro_writes {
        policy.grant(PermissionScope::MacroWrite);
    }

    Ok(McpBridge::new(
        policy,
        RateLimiter::default(),
        audit_log,
        Box::new(backend),
    ))
}

/// Run the standalone server on the standard input and output.
///
/// The function returns when the standard input ends, which is what
/// happens when the client closes the pipe.
pub fn run_stdio_server(options: &HeadlessServerOptions) -> Result<(), StdioError> {
    let mut bridge = headless_bridge(options)?;
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let reader = stdin.lock();
    let writer = stdout.lock();

    StdioServer::new(&mut bridge)
        .with_client_id(options.client_id.clone())
        .serve(reader, writer)
}

/// Serve the standard input and output of a bridge that already exists.
///
/// The function is the door for a host that brings its own bridge — the
/// desktop application, for example, which owns the studio.  The client
/// name is the key of the window of the rate limiter.
pub fn serve_bridge(bridge: &mut McpBridge, client_id: &str) -> Result<(), StdioError> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let reader = stdin.lock();
    let writer = stdout.lock();

    StdioServer::new(bridge)
        .with_client_id(client_id.to_string())
        .serve(reader, writer)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standalone_server_refuses_the_tools_of_the_studio() {
        let backend = HeadlessBackend::new("/tmp/does-not-matter.db", "/tmp/does-not-matter");
        let error = backend
            .get_deck_state(&GetDeckStateArguments { deck: None })
            .expect_err("the studio is not reachable");
        assert!(matches!(error, McpError::Backend { .. }));
    }

    #[test]
    fn the_standalone_server_is_read_only() {
        let options = HeadlessServerOptions::new("/tmp/does-not-matter.db", "/tmp/does-not-matter");
        let bridge = headless_bridge(&options).expect("the bridge is built");
        let policy = bridge.policy();
        assert!(policy.allows(crate::mcp::tools::McpToolKind::SearchLibrary));
        assert!(policy.allows(crate::mcp::tools::McpToolKind::ListMacros));
        assert!(!policy.allows(crate::mcp::tools::McpToolKind::LoadTrack));
        assert!(!policy.allows(crate::mcp::tools::McpToolKind::TriggerCue));
        assert!(!policy.allows(crate::mcp::tools::McpToolKind::CreateMacro));
        assert!(!policy.allows(crate::mcp::tools::McpToolKind::ApplyMacro));
    }

    #[test]
    fn the_standalone_server_writes_a_macro_only_when_it_may() {
        let root = tempfile::tempdir().expect("a temporary directory");
        let options = HeadlessServerOptions::new("/tmp/does-not-matter.db", root.path())
            .with_macro_writes(true);
        let bridge = headless_bridge(&options).expect("the bridge is built");
        assert!(
            bridge
                .policy()
                .allows(crate::mcp::tools::McpToolKind::CreateMacro),
            "the policy grants the permission to write a macro"
        );

        let backend =
            HeadlessBackend::new("/tmp/does-not-matter.db", root.path()).with_macro_writes(true);

        let arguments = CreateMacroArguments {
            name: "Sweep".to_string(),
            duration_beats: 16.0,
            steps: vec![crate::mcp::macro_arguments::MacroStep {
                beat_offset: 0.0,
                channel: "crossfader".to_string(),
                value: 0.5,
            }],
        };

        let value = backend
            .create_macro(&arguments)
            .expect("the macro is written");
        assert_eq!(value["name"], "Sweep");
        assert!(root
            .path()
            .join(format!("{}.json", value["id"].as_str().unwrap()))
            .exists());

        // Without the permission the same call is refused.
        let backend = HeadlessBackend::new("/tmp/does-not-matter.db", root.path());
        let error = backend
            .create_macro(&arguments)
            .expect_err("the server does not write");
        assert!(matches!(error, McpError::Backend { .. }));
    }

    #[test]
    fn the_standalone_server_refuses_the_replay_of_a_macro() {
        let backend = HeadlessBackend::new("/tmp/does-not-matter.db", "/tmp/does-not-matter");
        let error = backend
            .apply_macro(&ApplyMacroArguments {
                macro_id: Some("agent-sweep".to_string()),
                name: None,
                deck: None,
            })
            .expect_err("there is no studio");
        assert!(matches!(error, McpError::Backend { .. }));
    }
}
