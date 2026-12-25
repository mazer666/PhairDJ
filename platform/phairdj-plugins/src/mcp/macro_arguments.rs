// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/macro_arguments.rs — the arguments of the two macro tools.
//!
//! Requirements: PLUG-007 (curated tool set), SEC-005 (agent access is
//! explicit, bounded and audited).
//!
//! The two tools that write and fire a macro have arguments of their own,
//! so they live in their own module: the arguments of the other tools stay
//! readable in one go.
//!
//! The validation is strict, like the validation of the other tools: a name
//! that is empty, a length that is not a number, a step that names a
//! control outside the curated set — every one of them is refused with a
//! message that says what is wrong, and never reaches the backend.

use phairdj_core::types::Deck;
use serde_json::{Map, Value};

use crate::mcp::macro_channels;
use crate::mcp::tools::McpToolKind;
use crate::mcp::McpError;

/// The largest number of characters a name of a macro may have.
pub const MAX_MACRO_NAME_LENGTH: usize = 128;

/// The shortest macro an agent may write, in beats.
pub const MIN_DURATION_BEATS: f64 = 4.0;

/// The longest macro an agent may write, in beats.
pub const MAX_DURATION_BEATS: f64 = 64.0;

/// The largest number of steps a macro an agent wrote may have.
pub const MAX_STEPS: usize = 64;

/// The arguments of `create_macro`.
#[derive(Debug, Clone, PartialEq)]
pub struct CreateMacroArguments {
    /// The name the user will see in the store.
    pub name: String,
    /// The length of the macro in beats.
    pub duration_beats: f64,
    /// The control changes of the macro, in the order they happen.
    pub steps: Vec<MacroStep>,
}

/// One control change of a macro.
#[derive(Debug, Clone, PartialEq)]
pub struct MacroStep {
    /// The position of the change in beats from the start of the macro.
    pub beat_offset: f64,
    /// The control the change drives.
    pub channel: String,
    /// The value the control is set to.
    pub value: f64,
}

/// The arguments of `apply_macro`.
#[derive(Debug, Clone, PartialEq)]
pub struct ApplyMacroArguments {
    /// The identifier of the macro.
    pub macro_id: Option<String>,
    /// The name of the macro.
    pub name: Option<String>,
    /// The deck the replay is anchored to.
    pub deck: Option<Deck>,
}

/// Parse the arguments of `create_macro`.
pub fn parse_create_macro(object: &Map<String, Value>) -> Result<CreateMacroArguments, McpError> {
    let tool = McpToolKind::CreateMacro;
    reject_unknown_keys(tool, object, &["name", "duration_beats", "steps"])?;

    let name = required_string(tool, object, "name")?;
    if name.chars().count() > MAX_MACRO_NAME_LENGTH {
        return Err(invalid_arguments(
            tool,
            format!("the argument 'name' must hold at most {MAX_MACRO_NAME_LENGTH} characters"),
        ));
    }

    let duration_beats = required_number(tool, object, "duration_beats")?;
    if !(MIN_DURATION_BEATS..=MAX_DURATION_BEATS).contains(&duration_beats) {
        return Err(invalid_arguments(
            tool,
            format!(
                "the argument 'duration_beats' must be between {MIN_DURATION_BEATS} and \
                 {MAX_DURATION_BEATS}, but is {duration_beats}"
            ),
        ));
    }

    let steps = parse_steps(tool, object, duration_beats)?;

    Ok(CreateMacroArguments {
        name,
        duration_beats,
        steps,
    })
}

/// Parse the arguments of `apply_macro`.
pub fn parse_apply_macro(object: &Map<String, Value>) -> Result<ApplyMacroArguments, McpError> {
    let tool = McpToolKind::ApplyMacro;
    reject_unknown_keys(tool, object, &["macro_id", "name", "deck"])?;

    let macro_id = optional_string(tool, object, "macro_id")?;
    let name = optional_string(tool, object, "name")?;
    if macro_id.is_none() && name.is_none() {
        return Err(invalid_arguments(
            tool,
            "the arguments need a 'macro_id' or a 'name'".to_string(),
        ));
    }

    let deck = optional_deck(tool, object, "deck")?;

    Ok(ApplyMacroArguments {
        macro_id,
        name,
        deck,
    })
}

/// Parse the steps of a macro.
fn parse_steps(
    tool: McpToolKind,
    object: &Map<String, Value>,
    duration_beats: f64,
) -> Result<Vec<MacroStep>, McpError> {
    let value = object
        .get("steps")
        .ok_or_else(|| invalid_arguments(tool, "the argument 'steps' is missing".to_string()))?;
    let array = value.as_array().ok_or_else(|| {
        invalid_arguments(tool, "the argument 'steps' must be an array".to_string())
    })?;

    if array.is_empty() {
        return Err(invalid_arguments(
            tool,
            "the argument 'steps' must hold at least one step".to_string(),
        ));
    }
    if array.len() > MAX_STEPS {
        return Err(invalid_arguments(
            tool,
            format!("the argument 'steps' must hold at most {MAX_STEPS} steps"),
        ));
    }

    let mut steps = Vec::with_capacity(array.len());
    for (index, entry) in array.iter().enumerate() {
        steps.push(parse_step(tool, entry, index, duration_beats)?);
    }
    Ok(steps)
}

/// Parse one step of a macro.
fn parse_step(
    tool: McpToolKind,
    entry: &Value,
    index: usize,
    duration_beats: f64,
) -> Result<MacroStep, McpError> {
    let object = entry
        .as_object()
        .ok_or_else(|| invalid_arguments(tool, format!("the step {index} must be an object")))?;

    for key in object.keys() {
        if !["beat_offset", "channel", "value"].contains(&key.as_str()) {
            return Err(invalid_arguments(
                tool,
                format!("the step {index} has the unknown key '{key}'"),
            ));
        }
    }

    let beat_offset = step_number(tool, object, index, "beat_offset")?;
    if !(0.0..duration_beats).contains(&beat_offset) {
        return Err(invalid_arguments(
            tool,
            format!(
                "the 'beat_offset' of the step {index} must be between 0 and the length of \
                 the macro ({duration_beats} beats), but is {beat_offset}"
            ),
        ));
    }

    let channel = object
        .get("channel")
        .ok_or_else(|| invalid_arguments(tool, format!("the step {index} has no 'channel'")))?
        .as_str()
        .ok_or_else(|| {
            invalid_arguments(
                tool,
                format!("the 'channel' of the step {index} must be a string"),
            )
        })?
        .to_string();
    // The curated set of the core crate knows the channel, its scope and
    // the range of its values: the bridge and the studio read the same
    // table, so a step an agent writes can always be replayed
    // (PLUG-007, MACRO-008).
    let Some(range) = macro_channels::range_of(&channel) else {
        return Err(invalid_arguments(
            tool,
            format!("the 'channel' of the step {index} is not one of the curated controls"),
        ));
    };

    let value = step_number(tool, object, index, "value")?;
    if !range.contains(value) {
        return Err(invalid_arguments(
            tool,
            format!(
                "the 'value' of the step {index} must be between {} and {} for the channel \
                 '{channel}', but is {value}",
                range.min, range.max
            ),
        ));
    }

    Ok(MacroStep {
        beat_offset,
        channel,
        value,
    })
}

/// Read a number out of a step.
fn step_number(
    tool: McpToolKind,
    object: &Map<String, Value>,
    index: usize,
    key: &str,
) -> Result<f64, McpError> {
    let value = object
        .get(key)
        .ok_or_else(|| invalid_arguments(tool, format!("the step {index} has no '{key}'")))?;
    let number = value.as_f64().ok_or_else(|| {
        invalid_arguments(
            tool,
            format!("the '{key}' of the step {index} must be a number"),
        )
    })?;
    if !number.is_finite() {
        return Err(invalid_arguments(
            tool,
            format!("the '{key}' of the step {index} must be a finite number"),
        ));
    }
    Ok(number)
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

/// Read an optional string.
fn optional_string(
    tool: McpToolKind,
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<String>, McpError> {
    let Some(value) = object.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let text = value
        .as_str()
        .ok_or_else(|| invalid_arguments(tool, format!("the argument '{key}' must be a string")))?;
    if text.trim().is_empty() {
        return Err(invalid_arguments(
            tool,
            format!("the argument '{key}' must not be empty"),
        ));
    }
    Ok(Some(text.to_string()))
}

/// Read a required number.
fn required_number(
    tool: McpToolKind,
    object: &Map<String, Value>,
    key: &str,
) -> Result<f64, McpError> {
    let value = object
        .get(key)
        .ok_or_else(|| invalid_arguments(tool, format!("the argument '{key}' is missing")))?;
    let number = value
        .as_f64()
        .ok_or_else(|| invalid_arguments(tool, format!("the argument '{key}' must be a number")))?;
    if !number.is_finite() {
        return Err(invalid_arguments(
            tool,
            format!("the argument '{key}' must be a finite number"),
        ));
    }
    Ok(number)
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
    let text = value
        .as_str()
        .ok_or_else(|| invalid_arguments(tool, format!("the argument '{key}' must be a string")))?;
    match text.trim().to_ascii_uppercase().as_str() {
        "A" => Ok(Some(Deck::A)),
        "B" => Ok(Some(Deck::B)),
        _ => Err(invalid_arguments(
            tool,
            format!("the argument '{key}' must be 'A' or 'B', but is '{text}'"),
        )),
    }
}

/// Build an invalid-arguments error for a tool.
fn invalid_arguments(tool: McpToolKind, message: String) -> McpError {
    McpError::InvalidArgs {
        tool: tool.name().to_string(),
        message,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_valid_macro_is_parsed() {
        let arguments = parse_create_macro(&object(
            r#"{"name": "Filter sweep", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "deck.0.fader", "value": 0.25}, {"beat_offset": 8, "channel": "crossfader", "value": 0.75} ]}"#,
        ))
        .expect("the arguments are valid");

        assert_eq!(arguments.name, "Filter sweep");
        assert_eq!(arguments.duration_beats, 16.0);
        assert_eq!(arguments.steps.len(), 2);
        assert_eq!(arguments.steps[0].channel, "deck.0.fader");
        assert_eq!(arguments.steps[1].value, 0.75);
    }

    #[test]
    fn an_empty_name_is_refused() {
        let error = parse_create_macro(&object(
            r#"{"name": "  ", "duration_beats": 16, "steps": []}"#,
        ))
        .expect_err("the name is empty");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_length_out_of_range_is_refused() {
        let error = parse_create_macro(
            &object(r#"{"name": "Short", "duration_beats": 2, "steps": [ {"beat_offset": 0, "channel": "crossfader", "value": 0.5}]}"#),
        )
        .expect_err("the macro is too short");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_macro_without_a_step_is_refused() {
        let error = parse_create_macro(&object(
            r#"{"name": "Empty", "duration_beats": 16, "steps": []}"#,
        ))
        .expect_err("no steps");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_macro_of_the_echo_of_a_deck_is_accepted() {
        // The wet mix of the echo is one of the curated controls, so an
        // agent can write the macro of an *Echo Out* transition
        // (MACRO-005, MACRO-008).
        let arguments = parse_create_macro(&object(
            r#"{"name": "Echo out", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "deck.0.fx.echo.wet", "value": 0.75} ]}"#,
        ))
        .expect("the arguments are valid");

        assert_eq!(arguments.steps[0].channel, "deck.0.fx.echo.wet");
    }

    #[test]
    fn a_control_outside_the_curated_set_is_refused() {
        let error = parse_create_macro(
            &object(r#"{"name": "Wrong", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "master.gain", "value": 0.5}]}"#),
        )
        .expect_err("unknown control");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_step_outside_the_length_of_the_macro_is_refused() {
        let error = parse_create_macro(
            &object(r#"{"name": "Late", "duration_beats": 4, "steps": [ {"beat_offset": 8, "channel": "crossfader", "value": 0.5}]}"#),
        )
        .expect_err("the step lies behind the macro");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_value_out_of_range_is_refused() {
        let error = parse_create_macro(
            &object(r#"{"name": "Loud", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "crossfader", "value": 4.0}]}"#),
        )
        .expect_err("the value is out of range");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_macro_that_drives_the_resonance_of_the_filter_is_accepted() {
        // The resonance of the filter is a control of the studio, so an
        // agent may drive it; its range is the one of the engine, 0.5 to
        // 10.0 (PLUG-007, MIXER-002).
        for channel in ["deck.0.filter_resonance", "deck.1.filter_resonance"] {
            for value in [0.5, std::f64::consts::FRAC_1_SQRT_2, 10.0] {
                let arguments = parse_create_macro(&object(&format!(
                    r#"{{"name": "Resonance", "duration_beats": 16, "steps": [ {{"beat_offset": 0, "channel": "{channel}", "value": {value}}}]}}"#
                )))
                .expect("the arguments are valid");

                assert_eq!(arguments.steps[0].channel, channel);
                assert_eq!(arguments.steps[0].value, value);
            }
        }
    }

    #[test]
    fn a_resonance_outside_the_range_of_the_engine_is_refused() {
        for value in [0.4, 10.1, -1.0] {
            let error = parse_create_macro(&object(&format!(
                r#"{{"name": "Resonance", "duration_beats": 16, "steps": [ {{"beat_offset": 0, "channel": "deck.0.filter_resonance", "value": {value}}}]}}"#
            )))
            .expect_err("the resonance is out of range");
            assert!(matches!(error, McpError::InvalidArgs { .. }));
        }
    }

    #[test]
    fn the_range_of_a_value_is_the_one_of_its_channel() {
        // The trim of a deck runs from 0.25 to 2.0 and the sweep of the
        // filter is bipolar; a value that belongs to another channel is
        // refused, and a value inside the range of its own channel is
        // accepted.
        let accepted = parse_create_macro(&object(
            r#"{"name": "Trim", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "deck.0.trim", "value": 1.5}]}"#,
        ))
        .expect("the trim accepts 1.5");
        assert_eq!(accepted.steps[0].value, 1.5);

        let accepted = parse_create_macro(&object(
            r#"{"name": "Low-pass", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "deck.0.filter", "value": -0.5}]}"#,
        ))
        .expect("the sweep of the filter is bipolar");
        assert_eq!(accepted.steps[0].value, -0.5);

        let error = parse_create_macro(&object(
            r#"{"name": "Loud trim", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "deck.0.trim", "value": 0.1}]}"#,
        ))
        .expect_err("the trim does not go below 0.25");
        assert!(matches!(error, McpError::InvalidArgs { .. }));

        let error = parse_create_macro(&object(
            r#"{"name": "Loud fader", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "deck.0.fader", "value": 1.5}]}"#,
        ))
        .expect_err("the fader stops at 1.0");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn an_unknown_key_of_a_step_is_refused() {
        let error = parse_create_macro(
            &object(r#"{"name": "Extra", "duration_beats": 16, "steps": [ {"beat_offset": 0, "channel": "crossfader", "value": 0.5, "gain": 1.0}]}"#),
        )
        .expect_err("unknown key");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    #[test]
    fn a_macro_is_addressed_by_an_id_or_by_a_name() {
        let by_id = parse_apply_macro(&object(r#"{"macro_id": "agent-sweep"}"#)).expect("valid");
        assert_eq!(by_id.macro_id.as_deref(), Some("agent-sweep"));
        assert!(by_id.name.is_none());

        let by_name =
            parse_apply_macro(&object(r#"{"name": "Sweep", "deck": "B"}"#)).expect("valid");
        assert_eq!(by_name.name.as_deref(), Some("Sweep"));
        assert_eq!(by_name.deck, Some(Deck::B));
    }

    #[test]
    fn a_macro_without_an_id_and_without_a_name_is_refused() {
        let error = parse_apply_macro(&object(r#"{"deck": "A"}"#)).expect_err("no macro named");
        assert!(matches!(error, McpError::InvalidArgs { .. }));
    }

    /// The arguments of a tool as an object.
    fn object(text: &str) -> Map<String, Value> {
        match serde_json::from_str::<Value>(text).expect("the arguments are JSON") {
            Value::Object(object) => object,
            _ => panic!("the arguments must be an object"),
        }
    }
}
