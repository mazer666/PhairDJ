// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! tools_tests.rs — the tests of the curated tool set of the MCP bridge.
//
//! Requirements: PLUG-007 (curated tool set), SEC-005 (agent access is
//! explicit, bounded and audited).

use super::tools::{McpPolicy, McpToolKind, PermissionScope};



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