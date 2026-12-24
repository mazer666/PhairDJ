// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp.rs — the MCP agent bridge of the desktop shell.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), PLUG-008
//! (agent tool audit and rate limiting), SEC-005 (agent access is
//! explicit, bounded and audited), SEC-006 (safe mode).
//!
//! The bridge of the plugins crate is the envelope around the agent:
//! the curated tool set, the permissions, the rate limit and the audit
//! log.  The shell adds three things:
//!
//!   * the access the user granted ([`McpAccess`]) — the bridge starts
//!     in the default-deny mode and stays there until the user says
//!     otherwise (SEC-005 criterion 1),
//!   * the safe mode — as long as it is on, the tools that move the
//!     decks are not reachable (SEC-006),
//!   * the way the studio answers a call.
//!
//! The studio belongs to the window thread, so the bridge does not hold
//! it.  It holds a published view of the studio and a queue of actions
//! the studio carries out: the window publishes the view with every
//! tick and empties the queue with every tick, so the studio stays the
//! only owner of the decks and of the engine.
//!
//! The actions behind the tools live in [`backend`]; the shell keeps
//! only the envelope and the access of the user here.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};

use iced::Task;
use phairdj_macros::MacroSummary;
use phairdj_plugins::mcp::audit::AuditLog;
use phairdj_plugins::mcp::tools::{McpPolicy, McpToolKind, PermissionScope};
use phairdj_plugins::mcp::{McpBridge as CuratedBridge, McpError, RateLimiter};
use serde_json::Value;

use crate::dj::{DeckState, DjMessage, DjState};

use backend::AgentBackend;

#[cfg(test)]
mod tests;

mod backend;

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

/// The name of the audit file in the user data directory.
pub const AUDIT_LOG_FILE: &str = "mcp_audit.jsonl";

/// The name of the exported audit file in the user data directory.
pub const AUDIT_EXPORT_FILE: &str = "mcp_audit_export.txt";

/// The number of calls a client may make per second (PLUG-008).
pub const REQUESTS_PER_SECOND: usize = 10;

/// The length of the sliding window of the rate limiter, in milliseconds.
const RATE_LIMIT_WINDOW_MS: u64 = 1_000;

// ---------------------------------------------------------------------------
// The access the user granted
// ---------------------------------------------------------------------------

/// What the agent may do.
///
/// The bridge starts in [`McpAccess::Inactive`]: the policy of the
/// bridge grants nothing, so every call is refused and every refusal
/// is written into the audit log (PLUG-007 criterion 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpAccess {
    /// No tool is reachable — the default-deny mode.
    Inactive,
    /// The agent may read: the library, the decks and the macros.
    ///
    /// This is the safe mode: the tools that move the decks stay out
    /// of reach.
    ReadOnly,
    /// The agent may also load tracks, change the tempo and trigger
    /// the cues of a deck, write a macro and fire one.
    ///
    /// The permission to write a macro comes with the permission to move
    /// the decks: the ladder of the scopes covers it (PLUG-007 criterion 3).
    TransportControl,
}

impl McpAccess {
    /// Every access, from the weakest to the strongest.
    pub const ALL: [McpAccess; 3] = [
        McpAccess::Inactive,
        McpAccess::ReadOnly,
        McpAccess::TransportControl,
    ];

    /// The name the interface shows.
    pub fn label(self) -> &'static str {
        match self {
            McpAccess::Inactive => "Inactive (default-deny)",
            McpAccess::ReadOnly => "Read-Only",
            McpAccess::TransportControl => "Transport Control (with macros)",
        }
    }

    /// The policy that belongs to the access.
    ///
    /// Every tool is enabled; a tool is reachable only when a granted
    /// scope covers the scope of the tool.  The safe mode therefore
    /// keeps the transport tools switched on but unreachable, and the
    /// refusal lands in the audit log.
    fn policy(self) -> McpPolicy {
        let mut policy = McpPolicy::new();

        for tool in McpToolKind::ALL {
            policy.enable(tool);
        }

        match self {
            McpAccess::Inactive => McpPolicy::deny_all(),
            McpAccess::ReadOnly => {
                policy.grant(PermissionScope::ReadOnly);
                policy.grant(PermissionScope::LibraryRead);
                policy
            }
            McpAccess::TransportControl => {
                policy.grant(PermissionScope::TransportControl);
                policy
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The view of the studio
// ---------------------------------------------------------------------------

/// The view of the studio that the bridge reads.
///
/// The window publishes the view with every tick.  The view is a copy,
/// never a second source of truth: the studio keeps the decks and the
/// engine, the view only carries what an agent may read.
#[derive(Debug, Clone, Default)]
pub struct StudioView {
    /// The two decks of the studio.
    pub decks: Vec<DeckState>,
    /// The macros of the user.
    pub macros: Vec<MacroSummary>,
    /// The sample rate of the engine.
    pub sample_rate: u32,
}

/// An action the studio carries out for the agent.
///
/// The action carries the message of the interface that does the work,
/// so the engine and the interface never disagree about the state of
/// the decks (MACRO-008).
#[derive(Debug)]
pub struct StudioAction {
    /// The message of the interface that carries out the action.
    pub message: DjMessage,
    /// The channel that answers the call.
    pub reply: mpsc::Sender<Result<(), String>>,
}

// ---------------------------------------------------------------------------
// The bridge
// ---------------------------------------------------------------------------

/// The agent bridge of the desktop shell.
///
/// The bridge holds the curated bridge of the plugins crate — the
/// policy, the rate limiter and the audit log — and the safe mode of
/// the shell.
pub struct McpBridge {
    /// The envelope of the plugins crate.
    bridge: CuratedBridge,
    /// What the user granted to the agent.
    access: McpAccess,
    /// The view of the studio the bridge reads.
    view: Arc<Mutex<StudioView>>,
    /// The actions the studio has to carry out.
    actions: Arc<Mutex<VecDeque<StudioAction>>>,
    /// The number of recorded calls, for the interface.
    audit_entries: Arc<AtomicUsize>,
    /// The directory the audit files live in.
    user_data_dir: PathBuf,
}

impl std::fmt::Debug for McpBridge {
    /// The bridge without its backend: the backend belongs to the
    /// window and may hold the studio.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpBridge")
            .field("access", &self.access)
            .field("audit_entries", &self.audit_entries.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl McpBridge {
    /// Build the bridge with an audit file in the user data directory.
    ///
    /// The audit file is created with mode 0600 and a symbolic link in
    /// its place is refused, so that the log cannot be redirected into
    /// a file the application does not own (SEC-004 criterion 3).
    pub fn new(user_data_dir: &Path, library_path: &Path) -> Result<Self, McpError> {
        let audit_log = AuditLog::with_file(user_data_dir.join(AUDIT_LOG_FILE))?;
        Ok(Self::with_audit_log(audit_log, user_data_dir, library_path))
    }

    /// Build the bridge whose audit log stays in memory.
    ///
    /// The bridge is used when the audit file cannot be written; the
    /// calls are still audited, but only for this session.
    pub fn in_memory(user_data_dir: &Path, library_path: &Path) -> Self {
        Self::with_audit_log(AuditLog::in_memory(), user_data_dir, library_path)
    }

    /// Build the bridge around an audit log.
    fn with_audit_log(audit_log: AuditLog, user_data_dir: &Path, library_path: &Path) -> Self {
        let view = Arc::new(Mutex::new(StudioView::default()));
        let actions = Arc::new(Mutex::new(VecDeque::new()));
        let backend = AgentBackend::new(
            Arc::clone(&view),
            Arc::clone(&actions),
            library_path,
            user_data_dir,
        );

        Self {
            bridge: CuratedBridge::new(
                McpAccess::Inactive.policy(),
                RateLimiter::new(REQUESTS_PER_SECOND, RATE_LIMIT_WINDOW_MS),
                audit_log,
                Box::new(backend),
            ),
            access: McpAccess::Inactive,
            view,
            actions,
            audit_entries: Arc::new(AtomicUsize::new(0)),
            user_data_dir: user_data_dir.to_path_buf(),
        }
    }

    /// What the user granted to the agent.
    pub fn access(&self) -> McpAccess {
        self.access
    }

    /// True while the tools that move the decks are out of reach.
    pub fn safe_mode(&self) -> bool {
        self.access != McpAccess::TransportControl
    }

    /// Grant the access the user chose.
    ///
    /// The grant is the deliberate action of the user; the policy of
    /// the bridge follows it at once.  The rate limiter, the audit log
    /// and the backend of the bridge stay as they are, so the change of
    /// the access does not lose the history of the calls.
    pub fn set_access(&mut self, access: McpAccess) {
        self.access = access;
        self.bridge.set_policy(access.policy());
    }

    /// The number of tools the agent may call.
    pub fn active_tool_count(&self) -> usize {
        McpToolKind::ALL
            .into_iter()
            .filter(|tool| self.bridge.policy().allows(*tool))
            .count()
    }

    /// The names of the tools the agent may call.
    ///
    /// The list is what the interface shows and what the agent is told
    /// about; a tool that is not in the list is refused.
    pub fn reachable_tools(&self) -> Vec<&'static str> {
        McpToolKind::ALL
            .into_iter()
            .filter(|tool| self.bridge.policy().allows(*tool))
            .map(|tool| tool.name())
            .collect()
    }

    /// The number of recorded calls.
    pub fn audit_entry_count(&self) -> usize {
        self.audit_entries.load(Ordering::Relaxed)
    }

    /// The file the calls are written into.
    pub fn audit_log_path(&self) -> Option<&Path> {
        self.bridge.audit_log().sink()
    }

    /// Call a tool on behalf of an agent.
    ///
    /// Every call leaves an entry in the audit log, also the refused
    /// ones (PLUG-008 criterion 1).
    ///
    /// The transport that carries the call of an external agent is the
    /// MCP server of the shell; it arrives with the server and not with
    /// the bridge.  Until then the path is covered by the tests of the
    /// module, which is why the compiler is told that the method is not
    /// dead code outside of the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn invoke(&mut self, tool: &str, arguments: &str) -> Result<Value, McpError> {
        let result = self.bridge.invoke(tool, arguments);
        self.audit_entries
            .store(self.bridge.audit_log().len(), Ordering::Relaxed);
        result
    }

    /// The view of the studio the bridge reads.
    #[cfg(test)]
    pub fn view(&self) -> &Arc<Mutex<StudioView>> {
        &self.view
    }

    /// The actions the studio has to carry out.
    #[cfg(test)]
    pub fn actions(&self) -> &Arc<Mutex<VecDeque<StudioAction>>> {
        &self.actions
    }

    /// Publish the view of the studio.
    ///
    /// The window calls this with every tick, so the agent reads a
    /// view that is at most one tick old.
    pub fn publish_view(&self, studio: &DjState) {
        let mut view = lock(&self.view);
        view.decks = vec![studio.deck(0).clone(), studio.deck(1).clone()];
        view.macros = studio.macros().saved_macros().to_vec();
        view.sample_rate = studio.sample_rate();
    }

    /// Carry out the actions the agent asked for.
    ///
    /// The actions run through the same messages as the actions of the
    /// user, so the engine and the interface never disagree.
    pub fn apply_actions(&self, studio: &mut DjState) -> Task<DjMessage> {
        let mut tasks: Vec<Task<DjMessage>> = Vec::new();

        loop {
            let action = {
                let mut queue = lock(&self.actions);
                queue.pop_front()
            };
            let Some(action) = action else {
                break;
            };

            let StudioAction { message, reply } = action;
            let task = crate::dj::update(studio, message);
            // The answer goes out after the action was carried out, so
            // the agent never sees a success that did not happen.
            let _ = reply.send(Ok(()));
            tasks.push(task);
        }

        Task::batch(tasks)
    }

    /// Write the audit log into a text file the user can read.
    ///
    /// The export is the plain text of the log (PLUG-008 criterion 3);
    /// the file is created with mode 0600, because the log belongs to
    /// the user alone.
    pub fn export_audit_log(&self) -> Result<PathBuf, String> {
        let path = self.user_data_dir.join(AUDIT_EXPORT_FILE);
        let text = self.bridge.audit_log().export_text();

        write_private_file(&path, &text)
            .map_err(|error| format!("The audit log could not be written ({error})."))?;

        Ok(path)
    }
}

/// Write a file that belongs to the user alone.
fn write_private_file(path: &Path, content: &str) -> Result<(), String> {
    use std::io::Write;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            phairdj_core::config::ensure_private_dir(parent)
                .map_err(|error| format!("the directory could not be prepared: {error}"))?;
        }
    }

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options
        .open(path)
        .map_err(|error| format!("the file could not be opened: {error}"))?;
    file.write_all(content.as_bytes())
        .map_err(|error| format!("the file could not be written: {error}"))?;

    Ok(())
}

/// Lock a value, even when a thread panicked while it held the lock.
pub(super) fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|error| error.into_inner())
}
