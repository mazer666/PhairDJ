// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! arguments.rs — the arguments of the curated MCP tools.
//!
//! Requirements: PLUG-007 (curated tool set), SEC-005 (agent access is
//! explicit, bounded and audited).
//!
//! Every tool receives a JSON object from the agent.  The bridge parses
//! that object into a typed argument structure *before* the call reaches
//! the backend, so a backend never has to defend itself against a
//! malformed document.  A document that is not valid JSON, that is not an
//! object, that carries an unknown key or whose values are out of range
//! is refused with [`McpError::InvalidArgs`] and never reaches the
//! backend.
//!
//! The validation is strict on purpose: an agent that passes a key the
//! tool does not know made a mistake, and silently ignoring the key would
//! hide it.

use phairdj_core::config::CrossfaderCurve;
use phairdj_core::types::{Deck, TrackId};
use serde_json::{Map, Value};

use crate::mcp::tools::McpToolKind;
use crate::mcp::McpError;

pub use crate::mcp::macro_arguments::{
    ApplyMacroArguments, CreateMacroArguments, MacroStep, MAX_CONTROL_VALUE, MAX_DURATION_BEATS,
    MAX_MACRO_NAME_LENGTH, MAX_STEPS, MIN_CONTROL_VALUE, MIN_DURATION_BEATS,
};

pub use crate::mcp::hot_cues::{cue_names, hot_cue_names, CuePoint, HotCueSlot, HOT_CUE_SLOTS};

/// The largest number of rows a listing tool returns.
pub const MAX_LIST_LIMIT: u32 = 200;

/// The number of rows a listing tool returns when the caller names no limit.
pub const DEFAULT_LIST_LIMIT: u32 = 50;

/// The arguments of `search_library`.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchLibraryArguments {
    /// The text the search matches against title, artist and album.
    pub query: String,
    /// The largest number of rows to return.
    pub limit: u32,
}

/// The arguments of `get_deck_state`.
#[derive(Debug, Clone, PartialEq)]
pub struct GetDeckStateArguments {
    /// The deck to report; `None` means both decks.
    pub deck: Option<Deck>,
}

/// The arguments of `load_track`.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadTrackArguments {
    /// The deck the track is loaded onto.
    pub deck: Deck,
    /// The track of the library to load.
    pub track_id: TrackId,
}

/// The arguments of `set_tempo_ratio`.
#[derive(Debug, Clone, PartialEq)]
pub struct SetTempoRatioArguments {
    /// The deck whose speed is changed.
    pub deck: Deck,
    /// The playback speed (1.0 is normal speed).
    pub ratio: f32,
}

/// The arguments of `trigger_cue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerCueArguments {
    /// The deck the cue is triggered on.
    pub deck: Deck,
    /// The cue to trigger.
    pub cue: CuePoint,
}

/// The arguments of `list_macros`.
#[derive(Debug, Clone, PartialEq)]
pub struct ListMacrosArguments {
    /// The largest number of macros to return.
    pub limit: u32,
}

/// The names of the curves the crossfader follows, as the agent sees them.
///
/// The names are the names of the settings file, so the curve an agent
/// names is the curve the user finds in the settings of the studio
/// (MIXER-003).
pub fn curve_names() -> Vec<&'static str> {
    CrossfaderCurve::ALL
        .iter()
        .map(|curve| curve.as_str())
        .collect()
}

/// The arguments of `set_crossfader_curve`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetCrossfaderCurveArguments {
    /// The curve the crossfader follows from now on.
    pub curve: CrossfaderCurve,
}

/// The parsed arguments of a tool.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolArguments {
    /// Arguments of `search_library`.
    SearchLibrary(SearchLibraryArguments),
    /// Arguments of `get_deck_state`.
    GetDeckState(GetDeckStateArguments),
    /// Arguments of `load_track`.
    LoadTrack(LoadTrackArguments),
    /// Arguments of `set_tempo_ratio`.
    SetTempoRatio(SetTempoRatioArguments),
    /// Arguments of `trigger_cue`.
    TriggerCue(TriggerCueArguments),
    /// Arguments of `list_macros`.
    ListMacros(ListMacrosArguments),
    /// Arguments of `create_macro`.
    CreateMacro(CreateMacroArguments),
    /// Arguments of `apply_macro`.
    ApplyMacro(ApplyMacroArguments),
    /// Arguments of `set_crossfader_curve`.
    SetCrossfaderCurve(SetCrossfaderCurveArguments),
}

/// Parse the arguments of a tool into their typed form.
///
/// The tool name is only used for the error message; the caller has
/// already resolved it.
pub fn parse_arguments(tool: McpToolKind, args_json: &str) -> Result<ToolArguments, McpError> {
    let object = parse_object(tool, args_json)?;
    match tool {
        McpToolKind::SearchLibrary => {
            parse_search_library(&object).map(ToolArguments::SearchLibrary)
        }
        McpToolKind::GetDeckState => parse_get_deck_state(&object).map(ToolArguments::GetDeckState),
        McpToolKind::LoadTrack => parse_load_track(&object).map(ToolArguments::LoadTrack),
        McpToolKind::SetTempoRatio => {
            parse_set_tempo_ratio(&object).map(ToolArguments::SetTempoRatio)
        }
        McpToolKind::TriggerCue => parse_trigger_cue(&object).map(ToolArguments::TriggerCue),
        McpToolKind::ListMacros => parse_list_macros(&object).map(ToolArguments::ListMacros),
        McpToolKind::CreateMacro => {
            crate::mcp::macro_arguments::parse_create_macro(&object).map(ToolArguments::CreateMacro)
        }
        McpToolKind::ApplyMacro => {
            crate::mcp::macro_arguments::parse_apply_macro(&object).map(ToolArguments::ApplyMacro)
        }
        McpToolKind::SetCrossfaderCurve => {
            parse_set_crossfader_curve(&object).map(ToolArguments::SetCrossfaderCurve)
        }
    }
}

/// Parse the JSON document into an object.
fn parse_object(tool: McpToolKind, args_json: &str) -> Result<Map<String, Value>, McpError> {
    let parsed: Value = serde_json::from_str(args_json).map_err(|error| {
        invalid_arguments(tool, format!("the arguments are not valid JSON: {error}"))
    })?;
    match parsed {
        Value::Object(object) => Ok(object),
        _ => Err(invalid_arguments(
            tool,
            "the arguments must be a JSON object".to_string(),
        )),
    }
}

/// Refuse a key the tool does not know.
fn reject_unknown_keys(
    tool: McpToolKind,
    object: &Map<String, Value>,
    allowed: &[&str],
) -> Result<(), McpError> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid_arguments(
                tool,
                format!("unknown argument '{key}'; expected one of {allowed:?}"),
            ));
        }
    }
    Ok(())
}

/// Read a required string.
fn required_string(
    tool: McpToolKind,
    object: &Map<String, Value>,
    key: &str,
) -> Result<String, McpError> {
    let value = object
        .get(key)
        .ok_or_else(|| invalid_arguments(tool, format!("the argument '{key}' is missing")))?;
    let text = value
        .as_str()
        .ok_or_else(|| invalid_arguments(tool, format!("the argument '{key}' must be a string")))?;
    if text.trim().is_empty() {
        return Err(invalid_arguments(
            tool,
            format!("the argument '{key}' must not be empty"),
        ));
    }
    Ok(text.to_string())
}

/// Read an optional limit.
fn optional_limit(
    tool: McpToolKind,
    object: &Map<String, Value>,
    key: &str,
    default: u32,
) -> Result<u32, McpError> {
    let Some(value) = object.get(key) else {
        return Ok(default);
    };
    let number = value.as_u64().ok_or_else(|| {
        invalid_arguments(tool, format!("the argument '{key}' must be a whole number"))
    })?;
    if number == 0 || number > u64::from(MAX_LIST_LIMIT) {
        return Err(invalid_arguments(
            tool,
            format!("the argument '{key}' must be between 1 and {MAX_LIST_LIMIT}, but is {number}"),
        ));
    }
    Ok(number as u32)
}

/// Read a deck name ("A" or "B").
fn read_deck(value: &Value, tool: McpToolKind, key: &str) -> Result<Deck, McpError> {
    let text = value
        .as_str()
        .ok_or_else(|| invalid_arguments(tool, format!("the argument '{key}' must be a string")))?;
    match text.trim().to_ascii_uppercase().as_str() {
        "A" => Ok(Deck::A),
        "B" => Ok(Deck::B),
        _ => Err(invalid_arguments(
            tool,
            format!("the argument '{key}' must be 'A' or 'B', but is '{text}'"),
        )),
    }
}

/// Read a required deck.
fn required_deck(
    tool: McpToolKind,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Deck, McpError> {
    let value = object
        .get(key)
        .ok_or_else(|| invalid_arguments(tool, format!("the argument '{key}' is missing")))?;
    read_deck(value, tool, key)
}

/// Read an optional deck.
fn optional_deck(
    tool: McpToolKind,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<Deck>, McpError> {
    let Some(value) = object.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    read_deck(value, tool, key).map(Some)
}

/// Build an invalid-arguments error for a tool.
fn invalid_arguments(tool: McpToolKind, message: String) -> McpError {
    McpError::InvalidArgs {
        tool: tool.name().to_string(),
        message,
    }
}

/// Parse the arguments of `set_crossfader_curve`.
fn parse_set_crossfader_curve(
    object: &Map<String, Value>,
) -> Result<SetCrossfaderCurveArguments, McpError> {
    let tool = McpToolKind::SetCrossfaderCurve;
    reject_unknown_keys(tool, object, &["curve"])?;
    let value = object
        .get("curve")
        .ok_or_else(|| invalid_arguments(tool, "the argument 'curve' is missing".to_string()))?;
    let text = value.as_str().ok_or_else(|| {
        invalid_arguments(tool, "the argument 'curve' must be a string".to_string())
    })?;
    let curve = CrossfaderCurve::from_name(text).ok_or_else(|| {
        invalid_arguments(
            tool,
            format!(
                "the argument 'curve' must be one of {:?}, but is '{text}'",
                curve_names()
            ),
        )
    })?;
    Ok(SetCrossfaderCurveArguments { curve })
}

/// Parse the arguments of `search_library`.
fn parse_search_library(object: &Map<String, Value>) -> Result<SearchLibraryArguments, McpError> {
    let tool = McpToolKind::SearchLibrary;
    reject_unknown_keys(tool, object, &["query", "limit"])?;
    let query = required_string(tool, object, "query")?;
    let limit = optional_limit(tool, object, "limit", DEFAULT_LIST_LIMIT)?;
    Ok(SearchLibraryArguments { query, limit })
}

/// Parse the arguments of `get_deck_state`.
fn parse_get_deck_state(object: &Map<String, Value>) -> Result<GetDeckStateArguments, McpError> {
    let tool = McpToolKind::GetDeckState;
    reject_unknown_keys(tool, object, &["deck"])?;
    let deck = optional_deck(tool, object, "deck")?;
    Ok(GetDeckStateArguments { deck })
}

/// Parse the arguments of `load_track`.
fn parse_load_track(object: &Map<String, Value>) -> Result<LoadTrackArguments, McpError> {
    let tool = McpToolKind::LoadTrack;
    reject_unknown_keys(tool, object, &["deck", "track_id"])?;
    let deck = required_deck(tool, object, "deck")?;
    let track_id = required_string(tool, object, "track_id")?;
    let parsed = TrackId::parse(&track_id).map_err(|_| {
        invalid_arguments(
            tool,
            "the argument 'track_id' must be a track identifier (UUID)".to_string(),
        )
    })?;
    Ok(LoadTrackArguments {
        deck,
        track_id: parsed,
    })
}

/// Parse the arguments of `set_tempo_ratio`.
fn parse_set_tempo_ratio(object: &Map<String, Value>) -> Result<SetTempoRatioArguments, McpError> {
    let tool = McpToolKind::SetTempoRatio;
    reject_unknown_keys(tool, object, &["deck", "ratio"])?;
    let deck = required_deck(tool, object, "deck")?;
    let value = object
        .get("ratio")
        .ok_or_else(|| invalid_arguments(tool, "the argument 'ratio' is missing".to_string()))?;
    let ratio = value.as_f64().ok_or_else(|| {
        invalid_arguments(tool, "the argument 'ratio' must be a number".to_string())
    })?;
    if !ratio.is_finite() || !(0.5..=2.0).contains(&ratio) {
        return Err(invalid_arguments(
            tool,
            format!("the argument 'ratio' must be between 0.5 and 2.0, but is {ratio}"),
        ));
    }
    Ok(SetTempoRatioArguments {
        deck,
        ratio: ratio as f32,
    })
}

/// Parse the arguments of `trigger_cue`.
fn parse_trigger_cue(object: &Map<String, Value>) -> Result<TriggerCueArguments, McpError> {
    let tool = McpToolKind::TriggerCue;
    reject_unknown_keys(tool, object, &["deck", "cue"])?;
    let deck = required_deck(tool, object, "deck")?;
    let name = required_string(tool, object, "cue")?;
    let cue = CuePoint::from_name(&name).ok_or_else(|| {
        invalid_arguments(
            tool,
            format!(
                "the argument 'cue' must be 'play' or 'hot_cue_1' to 'hot_cue_8', but is '{name}'"
            ),
        )
    })?;
    Ok(TriggerCueArguments { deck, cue })
}

/// Parse the arguments of `list_macros`.
fn parse_list_macros(object: &Map<String, Value>) -> Result<ListMacrosArguments, McpError> {
    let tool = McpToolKind::ListMacros;
    reject_unknown_keys(tool, object, &["limit"])?;
    let limit = optional_limit(tool, object, "limit", DEFAULT_LIST_LIMIT)?;
    Ok(ListMacrosArguments { limit })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_valid_search_is_parsed() {
        let arguments = parse_arguments(
            McpToolKind::SearchLibrary,
            r#"{"query": "beck", "limit": 10}"#,
        )
        .expect("valid arguments");
        assert_eq!(
            arguments,
            ToolArguments::SearchLibrary(SearchLibraryArguments {
                query: "beck".into(),
                limit: 10,
            })
        );
    }

    #[test]
    fn a_search_without_a_limit_uses_the_default() {
        let arguments =
            parse_arguments(McpToolKind::SearchLibrary, r#"{"query": "beck"}"#).expect("valid");
        match arguments {
            ToolArguments::SearchLibrary(arguments) => {
                assert_eq!(arguments.limit, DEFAULT_LIST_LIMIT);
            }
            other => panic!("unexpected arguments: {other:?}"),
        }
    }

    #[test]
    fn broken_json_is_refused() {
        let error = parse_arguments(McpToolKind::SearchLibrary, "{").expect_err("broken json");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_json_array_is_refused() {
        let error = parse_arguments(McpToolKind::ListMacros, "[]").expect_err("not an object");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn an_unknown_argument_is_refused() {
        let error = parse_arguments(
            McpToolKind::SearchLibrary,
            r#"{"query": "beck", "path": "/music"}"#,
        )
        .expect_err("unknown argument");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_missing_argument_is_refused() {
        let error = parse_arguments(McpToolKind::LoadTrack, r#"{"deck": "A"}"#)
            .expect_err("missing track id");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_track_id_must_be_a_uuid() {
        let error = parse_arguments(
            McpToolKind::LoadTrack,
            r#"{"deck": "A", "track_id": "not-a-uuid"}"#,
        )
        .expect_err("invalid track id");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn the_deck_name_is_case_insensitive() {
        let arguments =
            parse_arguments(McpToolKind::GetDeckState, r#"{"deck": "b"}"#).expect("valid");
        assert_eq!(
            arguments,
            ToolArguments::GetDeckState(GetDeckStateArguments {
                deck: Some(Deck::B)
            })
        );
    }

    #[test]
    fn an_unknown_deck_is_refused() {
        let error = parse_arguments(McpToolKind::GetDeckState, r#"{"deck": "C"}"#)
            .expect_err("unknown deck");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_tempo_ratio_out_of_range_is_refused() {
        let error = parse_arguments(McpToolKind::SetTempoRatio, r#"{"deck": "A", "ratio": 4.0}"#)
            .expect_err("out of range");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn an_unknown_cue_is_refused() {
        let error = parse_arguments(
            McpToolKind::TriggerCue,
            r#"{"deck": "A", "cue": "explode"}"#,
        )
        .expect_err("unknown cue");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn the_fifth_hot_cue_is_parsed() {
        let arguments = parse_arguments(
            McpToolKind::TriggerCue,
            r#"{"deck": "A", "cue": "hot_cue_5"}"#,
        )
        .expect("valid arguments");

        assert_eq!(
            arguments,
            ToolArguments::TriggerCue(TriggerCueArguments {
                deck: Deck::A,
                cue: CuePoint::HotCue {
                    slot: HotCueSlot::new(5).expect("the pad exists"),
                },
            })
        );
    }

    #[test]
    fn the_eighth_hot_cue_is_parsed() {
        let arguments = parse_arguments(
            McpToolKind::TriggerCue,
            r#"{"deck": "B", "cue": "hot_cue_8"}"#,
        )
        .expect("valid arguments");

        assert_eq!(
            arguments,
            ToolArguments::TriggerCue(TriggerCueArguments {
                deck: Deck::B,
                cue: CuePoint::HotCue {
                    slot: HotCueSlot::new(8).expect("the pad exists"),
                },
            })
        );
    }

    #[test]
    fn the_ninth_hot_cue_is_refused() {
        let error = parse_arguments(
            McpToolKind::TriggerCue,
            r#"{"deck": "A", "cue": "hot_cue_9"}"#,
        )
        .expect_err("there is no ninth pad");

        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }
}
