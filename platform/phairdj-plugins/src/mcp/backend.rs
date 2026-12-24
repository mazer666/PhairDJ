// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! backend.rs — the interface the host implements for the MCP bridge.
//!
//! Requirements: PLUG-007 (curated tool set), SEC-005 (agent access is
//! explicit, bounded and audited).
//!
//! The bridge owns the policy, the rate limit and the audit log; the
//! application owns the library and the audio engine.  The two meet at
//! this trait: the bridge has already checked the permission, the rate
//! limit and the arguments when a method is called, so an implementation
//! only performs the action and reports the result.
//!
//! The implementation lives in the application shell, because the shell
//! owns the engine instance and the open library — the bridge never opens
//! a second audio device or a second database.

use serde_json::Value;

use crate::mcp::arguments::{
    ApplyMacroArguments, CreateMacroArguments, GetDeckStateArguments, ListMacrosArguments,
    LoadTrackArguments, SearchLibraryArguments, SetCrossfaderCurveArguments,
    SetTempoRatioArguments, TriggerCueArguments,
};
use crate::mcp::McpError;

/// The actions behind the curated tool set.
///
/// Every method is called only after the bridge has accepted the call: the
/// tool is part of the curated set, the policy grants the scope of the
/// tool, the client stayed inside the rate limit and the arguments have
/// been parsed into their typed form.
pub trait McpBackend: Send + Sync {
    /// Search the library (`search_library`).
    fn search_library(&self, arguments: &SearchLibraryArguments) -> Result<Value, McpError>;

    /// Read the state of a deck (`get_deck_state`).
    fn get_deck_state(&self, arguments: &GetDeckStateArguments) -> Result<Value, McpError>;

    /// Load a track onto a deck (`load_track`).
    fn load_track(&self, arguments: &LoadTrackArguments) -> Result<Value, McpError>;

    /// Change the playback speed of a deck (`set_tempo_ratio`).
    fn set_tempo_ratio(&self, arguments: &SetTempoRatioArguments) -> Result<Value, McpError>;

    /// Trigger a cue of a deck (`trigger_cue`).
    fn trigger_cue(&self, arguments: &TriggerCueArguments) -> Result<Value, McpError>;

    /// List the macros of the user (`list_macros`).
    fn list_macros(&self, arguments: &ListMacrosArguments) -> Result<Value, McpError>;

    /// Write a macro into the store of the user (`create_macro`).
    ///
    /// The tool is a mutating one: it needs the permission to write, and
    /// the refusal of the safe mode is audited like every other refusal.
    fn create_macro(&self, arguments: &CreateMacroArguments) -> Result<Value, McpError>;

    /// Replay a macro of the store of the user (`apply_macro`).
    ///
    /// The tool moves the decks, so it needs the permission to control the
    /// transport; a host without a studio refuses it with a named error.
    fn apply_macro(&self, arguments: &ApplyMacroArguments) -> Result<Value, McpError>;

    /// Set the curve the crossfader follows (`set_crossfader_curve`).
    ///
    /// The curve is a setting of the user (MIXER-003); the tool changes the
    /// curve of the mixer, so it needs the permission to control the
    /// transport.  A host without a studio refuses it with a named error.
    fn set_crossfader_curve(
        &self,
        arguments: &SetCrossfaderCurveArguments,
    ) -> Result<Value, McpError>;
}
