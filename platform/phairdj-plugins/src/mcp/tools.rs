// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! tools.rs — the curated tool set of the MCP bridge.
//!
//! Requirements: PLUG-007 (curated tool set), SEC-005 (agent access is
//! explicit, bounded and audited).
//!
//! The bridge exposes exactly the tools listed in [`McpToolKind::ALL`].
//! Nothing else is reachable: a call to a name that is not in the list is
//! refused and written into the audit log (SEC-005 criterion 2).
//!
//! Every tool declares the [`PermissionScope`] it needs.  A [`McpPolicy`]
//! grants scopes and enables tools; a call is allowed only when the tool is
//! enabled *and* a granted scope covers the scope of the tool.  The default
//! policy grants nothing, so an unconfigured bridge refuses every call —
//! the bridge stays inert until the user activates it (SEC-005
//! criterion 1).

use std::collections::BTreeSet;

/// A permission the agent needs in order to call a tool.
///
/// The scopes form a ladder: a stronger scope covers the weaker ones.
/// `TransportControl` therefore also covers `MacroWrite`, `LibraryRead` and
/// `ReadOnly`, because a caller that may move the decks may also write a
/// macro and look at everything the application knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PermissionScope {
    /// Reading the state of the decks and the macro list.
    ReadOnly,
    /// Reading the library (search, metadata).
    LibraryRead,
    /// Writing a macro into the store of the user.
    MacroWrite,
    /// Changing what the decks do (loading, tempo, cue) and firing a macro.
    TransportControl,
}

impl PermissionScope {
    /// Every scope, from the weakest to the strongest.
    pub const ALL: [PermissionScope; 4] = [
        PermissionScope::ReadOnly,
        PermissionScope::LibraryRead,
        PermissionScope::MacroWrite,
        PermissionScope::TransportControl,
    ];

    /// The stable name of the scope, as it appears in the audit log.
    pub fn name(self) -> &'static str {
        match self {
            PermissionScope::ReadOnly => "read_only",
            PermissionScope::LibraryRead => "library_read",
            PermissionScope::MacroWrite => "macro_write",
            PermissionScope::TransportControl => "transport_control",
        }
    }

    /// The scope with this name, if it exists.
    pub fn from_name(name: &str) -> Option<Self> {
        PermissionScope::ALL
            .into_iter()
            .find(|scope| scope.name() == name)
    }

    /// The height of the scope in the permission ladder.
    ///
    /// `ReadOnly` is 0, `LibraryRead` is 1, `MacroWrite` is 2 and
    /// `TransportControl` is 3.
    pub fn rank(self) -> u8 {
        match self {
            PermissionScope::ReadOnly => 0,
            PermissionScope::LibraryRead => 1,
            PermissionScope::MacroWrite => 2,
            PermissionScope::TransportControl => 3,
        }
    }

    /// True when a grant of this scope covers `other`.
    pub fn implies(self, other: PermissionScope) -> bool {
        self.rank() >= other.rank()
    }
}

/// One tool of the curated set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum McpToolKind {
    /// Search the library for tracks.
    SearchLibrary,
    /// Read the state of a deck.
    GetDeckState,
    /// Load a track onto a deck.
    LoadTrack,
    /// Set the tempo ratio of a deck.
    SetTempoRatio,
    /// Trigger a hot cue or the play command of a deck.
    TriggerCue,
    /// List the macros of the user.
    ListMacros,
    /// Write a macro into the store of the user.
    CreateMacro,
    /// Fire a macro of the store of the user.
    ApplyMacro,
}

impl McpToolKind {
    /// Every tool of the curated set, in a stable order.
    pub const ALL: [McpToolKind; 8] = [
        McpToolKind::SearchLibrary,
        McpToolKind::GetDeckState,
        McpToolKind::LoadTrack,
        McpToolKind::SetTempoRatio,
        McpToolKind::TriggerCue,
        McpToolKind::ListMacros,
        McpToolKind::CreateMacro,
        McpToolKind::ApplyMacro,
    ];

    /// The stable name of the tool, as the agent sees it.
    pub fn name(self) -> &'static str {
        match self {
            McpToolKind::SearchLibrary => "search_library",
            McpToolKind::GetDeckState => "get_deck_state",
            McpToolKind::LoadTrack => "load_track",
            McpToolKind::SetTempoRatio => "set_tempo_ratio",
            McpToolKind::TriggerCue => "trigger_cue",
            McpToolKind::ListMacros => "list_macros",
            McpToolKind::CreateMacro => "create_macro",
            McpToolKind::ApplyMacro => "apply_macro",
        }
    }

    /// The tool with this name, if it is part of the curated set.
    pub fn from_name(name: &str) -> Option<Self> {
        McpToolKind::ALL
            .into_iter()
            .find(|tool| tool.name() == name)
    }

    /// The permission the tool needs.
    pub fn scope(self) -> PermissionScope {
        match self {
            McpToolKind::SearchLibrary => PermissionScope::LibraryRead,
            McpToolKind::GetDeckState => PermissionScope::ReadOnly,
            McpToolKind::LoadTrack => PermissionScope::TransportControl,
            McpToolKind::SetTempoRatio => PermissionScope::TransportControl,
            McpToolKind::TriggerCue => PermissionScope::TransportControl,
            McpToolKind::ListMacros => PermissionScope::ReadOnly,
            McpToolKind::CreateMacro => PermissionScope::MacroWrite,
            McpToolKind::ApplyMacro => PermissionScope::TransportControl,
        }
    }

    /// The JSON Schema of the arguments of the tool.
    ///
    /// The schema is the contract the agent reads in `tools/list`.  It
    /// describes exactly what [`arguments::parse_arguments`](crate::mcp::arguments::parse_arguments)
    /// accepts: the same keys, the same types and the same ranges — and
    /// nothing else, because an unknown key is refused.
    pub fn input_schema(self) -> serde_json::Value {
        use serde_json::json;

        let deck = json!({
            "type": "string",
            "description": "The deck to address.",
            "enum": ["A", "B"],
        });
        let limit = json!({
            "type": "integer",
            "description": "The largest number of rows to return.",
            "minimum": 1,
            "maximum": crate::mcp::arguments::MAX_LIST_LIMIT,
        });

        let (properties, required) = match self {
            McpToolKind::SearchLibrary => (
                json!({
                    "query": {
                        "type": "string",
                        "description": "The text matched against title, artist and album.",
                    },
                    "limit": limit,
                }),
                vec!["query"],
            ),
            McpToolKind::GetDeckState => (json!({ "deck": deck }), Vec::new()),
            McpToolKind::LoadTrack => (
                json!({
                    "deck": deck,
                    "track_id": {
                        "type": "string",
                        "description": "The identifier of the track in the library.",
                        "format": "uuid",
                    },
                }),
                vec!["deck", "track_id"],
            ),
            McpToolKind::SetTempoRatio => (
                json!({
                    "deck": deck,
                    "ratio": {
                        "type": "number",
                        "description": "The playback speed; 1.0 is normal speed.",
                        "minimum": 0.5,
                        "maximum": 2.0,
                    },
                }),
                vec!["deck", "ratio"],
            ),
            McpToolKind::TriggerCue => (
                json!({
                    "deck": deck,
                    "cue": {
                        "type": "string",
                        "description": "The cue to trigger on the deck.",
                        "enum": ["play", "hot_cue_1", "hot_cue_2", "hot_cue_3", "hot_cue_4"],
                    },
                }),
                vec!["deck", "cue"],
            ),
            McpToolKind::ListMacros => (json!({ "limit": limit }), Vec::new()),
            McpToolKind::CreateMacro => (
                json!({
                    "name": {
                        "type": "string",
                        "description": "The name the user will see in the store of the macros.",
                        "minLength": 1,
                        "maxLength": crate::mcp::arguments::MAX_MACRO_NAME_LENGTH,
                    },
                    "duration_beats": {
                        "type": "number",
                        "description": "The length of the macro in beats.",
                        "minimum": crate::mcp::arguments::MIN_DURATION_BEATS,
                        "maximum": crate::mcp::arguments::MAX_DURATION_BEATS,
                    },
                    "steps": {
                        "type": "array",
                        "description": "The control changes of the macro.",
                        "minItems": 1,
                        "maxItems": crate::mcp::arguments::MAX_STEPS,
                        "items": {
                            "type": "object",
                            "properties": {
                                "beat_offset": {
                                    "type": "number",
                                    "description": "The position of the change in beats from the start of the macro.",
                                    "minimum": 0.0,
                                },
                                "channel": {
                                    "type": "string",
                                    "description": "The control the change drives.",
                                    "enum": crate::mcp::macro_channels::all(),
                                },
                                "value": {
                                    "type": "number",
                                    "description": "The value the control is set to.",
                                    "minimum": crate::mcp::arguments::MIN_CONTROL_VALUE,
                                    "maximum": crate::mcp::arguments::MAX_CONTROL_VALUE,
                                },
                            },
                            "required": ["beat_offset", "channel", "value"],
                            "additionalProperties": false,
                        },
                    },
                }),
                vec!["name", "duration_beats", "steps"],
            ),
            McpToolKind::ApplyMacro => (
                json!({
                    "macro_id": {
                        "type": "string",
                        "description": "The identifier of the macro, as list_macros reports it.",
                    },
                    "name": {
                        "type": "string",
                        "description": "The name of the macro, when the identifier is not known.",
                    },
                    "deck": deck,
                }),
                Vec::new(),
            ),
        };

        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        })
    }

    /// A one-line description of the tool, shown to the agent.
    pub fn description(self) -> &'static str {
        match self {
            McpToolKind::SearchLibrary => {
                "Search the library for tracks by title, artist or album."
            }
            McpToolKind::GetDeckState => {
                "Read the playback state of a deck: loaded track, tempo and position."
            }
            McpToolKind::LoadTrack => "Load a track of the library onto a deck.",
            McpToolKind::SetTempoRatio => {
                "Set the playback speed of a deck (0.5 to 2.0, 1.0 is normal speed)."
            }
            McpToolKind::TriggerCue => "Trigger a hot cue of a deck or start its playback.",
            McpToolKind::ListMacros => "List the macros the user has recorded.",
            McpToolKind::CreateMacro => {
                "Write a transition macro into the store of the user: a name, a length in \
                 beats and the control changes the macro makes."
            }
            McpToolKind::ApplyMacro => {
                "Replay a macro of the store of the user, named by its identifier or its name."
            }
        }
    }
}

/// What the bridge lets an agent do.
///
/// The policy is a default-deny set: it starts empty and refuses every
/// call.  A tool becomes reachable only when it is enabled *and* the
/// granted scopes cover the scope of the tool.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct McpPolicy {
    /// The tools the user has enabled.
    enabled_tools: BTreeSet<McpToolKind>,
    /// The scopes the user has granted.
    granted_scopes: BTreeSet<PermissionScope>,
}

impl McpPolicy {
    /// A policy that allows nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// A policy that allows nothing (the default-deny policy).
    pub fn deny_all() -> Self {
        Self::default()
    }

    /// A policy that enables every tool and grants the read-only scopes.
    ///
    /// This is the safe mode of the bridge (SEC-006): the library may be
    /// read, the decks are not moved.  The tools that move the decks stay
    /// enabled but are unreachable, so a call to them is refused and the
    /// refusal lands in the audit log.
    pub fn read_only() -> Self {
        let mut policy = Self::new();
        for tool in McpToolKind::ALL {
            policy.enable(tool);
        }
        policy.grant(PermissionScope::ReadOnly);
        policy.grant(PermissionScope::LibraryRead);
        policy
    }

    /// A policy that enables every tool and grants every scope.
    ///
    /// The policy reaches the tools that move the decks; only the user
    /// may ask for it (SEC-005 criterion 1).
    pub fn transport_control() -> Self {
        let mut policy = Self::new();
        for tool in McpToolKind::ALL {
            policy.enable(tool);
        }
        policy.grant(PermissionScope::TransportControl);
        policy
    }

    /// Enable a tool and return the policy.
    pub fn with_tool(mut self, tool: McpToolKind) -> Self {
        self.enable(tool);
        self
    }

    /// Grant a scope and return the policy.
    pub fn with_scope(mut self, scope: PermissionScope) -> Self {
        self.grant(scope);
        self
    }

    /// Enable a tool.
    pub fn enable(&mut self, tool: McpToolKind) -> &mut Self {
        self.enabled_tools.insert(tool);
        self
    }

    /// Grant a scope.
    pub fn grant(&mut self, scope: PermissionScope) -> &mut Self {
        self.granted_scopes.insert(scope);
        self
    }

    /// True when the tool is enabled, independently of the granted scopes.
    pub fn is_enabled(&self, tool: McpToolKind) -> bool {
        self.enabled_tools.contains(&tool)
    }

    /// True when the scope was granted.
    pub fn has_scope(&self, scope: PermissionScope) -> bool {
        self.granted_scopes.contains(&scope)
    }

    /// True when the tool may be called with the granted scopes.
    pub fn allows(&self, tool: McpToolKind) -> bool {
        self.is_enabled(tool)
            && self
                .granted_scopes
                .iter()
                .any(|granted| granted.implies(tool.scope()))
    }

    /// The enabled tools, in a stable order.
    pub fn enabled_tools(&self) -> Vec<McpToolKind> {
        self.enabled_tools.iter().copied().collect()
    }

    /// The granted scopes, from the weakest to the strongest.
    pub fn granted_scopes(&self) -> Vec<PermissionScope> {
        self.granted_scopes.iter().copied().collect()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::McpError;
    use serde_json::json;

    #[test]
    fn the_default_policy_refuses_every_tool() {
        let policy = McpPolicy::default();
        for tool in McpToolKind::ALL {
            assert!(!policy.allows(tool));
            assert!(!policy.is_enabled(tool));
        }
    }

    #[test]
    fn the_tool_names_are_stable() {
        assert_eq!(McpToolKind::SearchLibrary.name(), "search_library");
        assert_eq!(McpToolKind::GetDeckState.name(), "get_deck_state");
        assert_eq!(McpToolKind::LoadTrack.name(), "load_track");
        assert_eq!(McpToolKind::SetTempoRatio.name(), "set_tempo_ratio");
        assert_eq!(McpToolKind::TriggerCue.name(), "trigger_cue");
        assert_eq!(McpToolKind::ListMacros.name(), "list_macros");
        assert_eq!(McpToolKind::CreateMacro.name(), "create_macro");
        assert_eq!(McpToolKind::ApplyMacro.name(), "apply_macro");
    }

    #[test]
    fn every_tool_name_resolves_back_to_its_tool() {
        for tool in McpToolKind::ALL {
            assert_eq!(McpToolKind::from_name(tool.name()), Some(tool));
        }
    }

    #[test]
    fn an_unknown_name_resolves_to_nothing() {
        assert_eq!(McpToolKind::from_name("drop_database"), None);
        assert_eq!(McpToolKind::from_name(""), None);
        assert_eq!(McpToolKind::from_name("Search_Library"), None);
    }

    #[test]
    fn the_transport_scope_covers_the_weaker_scopes() {
        assert!(PermissionScope::TransportControl.implies(PermissionScope::ReadOnly));
        assert!(PermissionScope::TransportControl.implies(PermissionScope::LibraryRead));
        assert!(PermissionScope::LibraryRead.implies(PermissionScope::ReadOnly));
        assert!(!PermissionScope::ReadOnly.implies(PermissionScope::LibraryRead));
        assert!(!PermissionScope::ReadOnly.implies(PermissionScope::TransportControl));
        assert!(!PermissionScope::LibraryRead.implies(PermissionScope::TransportControl));
    }

    #[test]
    fn the_scope_names_round_trip() {
        for scope in PermissionScope::ALL {
            assert_eq!(PermissionScope::from_name(scope.name()), Some(scope));
        }
    }

    #[test]
    fn a_read_only_grant_does_not_reach_the_transport_tools() {
        let policy = McpPolicy::new()
            .with_scope(PermissionScope::ReadOnly)
            .with_tool(McpToolKind::GetDeckState)
            .with_tool(McpToolKind::ListMacros)
            .with_tool(McpToolKind::SetTempoRatio);

        assert!(policy.allows(McpToolKind::GetDeckState));
        assert!(policy.allows(McpToolKind::ListMacros));
        assert!(!policy.allows(McpToolKind::SetTempoRatio));
        assert!(!policy.allows(McpToolKind::SearchLibrary));
    }

    #[test]
    fn a_granted_scope_alone_does_not_enable_a_tool() {
        let policy = McpPolicy::new().with_scope(PermissionScope::TransportControl);
        assert!(!policy.allows(McpToolKind::LoadTrack));
        assert!(policy.has_scope(PermissionScope::TransportControl));
    }

    #[test]
    fn an_enabled_tool_without_a_scope_is_refused() {
        let policy = McpPolicy::new().with_tool(McpToolKind::ListMacros);
        assert!(!policy.allows(McpToolKind::ListMacros));
    }

    #[test]
    fn the_library_scope_reaches_the_search_but_not_the_transport_tools() {
        let policy = McpPolicy::new()
            .with_scope(PermissionScope::LibraryRead)
            .with_tool(McpToolKind::SearchLibrary);
        assert!(policy.allows(McpToolKind::SearchLibrary));
        assert!(!policy.allows(McpToolKind::LoadTrack));
    }

    #[test]
    fn the_error_type_is_named_for_every_refusal() {
        let error = McpError::UnknownTool {
            name: "drop_database".into(),
        };
        assert_eq!(error.code(), "unknown_tool");
    }

    #[test]
    fn the_read_only_policy_reaches_neither_macro_tool() {
        let policy = McpPolicy::read_only();
        assert!(!policy.allows(McpToolKind::CreateMacro));
        assert!(!policy.allows(McpToolKind::ApplyMacro));
        assert!(policy.allows(McpToolKind::ListMacros));
    }

    #[test]
    fn the_transport_scope_reaches_the_macro_tools() {
        let policy = McpPolicy::transport_control();
        assert!(policy.allows(McpToolKind::CreateMacro));
        assert!(policy.allows(McpToolKind::ApplyMacro));
    }

    #[test]
    fn the_macro_scope_covers_the_weaker_scopes() {
        assert!(PermissionScope::MacroWrite.implies(PermissionScope::ReadOnly));
        assert!(PermissionScope::MacroWrite.implies(PermissionScope::LibraryRead));
        assert!(!PermissionScope::LibraryRead.implies(PermissionScope::MacroWrite));
        assert!(!PermissionScope::ReadOnly.implies(PermissionScope::MacroWrite));
    }

    #[test]
    fn the_schema_of_the_macro_tools_carries_their_contract() {
        let schema = McpToolKind::CreateMacro.input_schema();
        assert_eq!(
            schema["required"],
            json!(["name", "duration_beats", "steps"])
        );
        assert!(
            schema["properties"]["steps"]["items"]["properties"]["channel"]["enum"]
                .as_array()
                .expect("the curated controls")
                .iter()
                .any(|name| name == "deck.0.fader")
        );

        let schema = McpToolKind::ApplyMacro.input_schema();
        assert!(schema["properties"]["macro_id"].is_object());
        assert!(schema["properties"]["name"].is_object());
        assert!(schema["properties"]["deck"].is_object());
    }
}
