// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mcp/macro_documents.rs — the macro documents an agent may write.
//!
//! Requirements: PLUG-007 (curated tool set), MACRO-002 (macro storage
//! format), MACRO-003 (beat-relative anchoring).
//!
//! The bridge turns the arguments of a `create_macro` call into a document
//! of the macro store and writes it into the store of the user.  The
//! document is the plain format of the store, so that a macro an agent
//! wrote is a macro the user can read, edit and replay like any other
//! (MACRO-002, MACRO-008).
//!
//! The events of the document are given in bars, because that is the unit
//! the store keeps: the position of a step in beats is divided by the
//! number of beats in a bar, so that the macro keeps its musical position
//! when the deck runs at another tempo (MACRO-003).

use phairdj_core::types::Deck;
use phairdj_core::TrackId;
use phairdj_macros::{Macro, MacroAnchor, MacroEvent, MacroStore, BEATS_PER_BAR};

use crate::mcp::arguments::CreateMacroArguments;
use crate::mcp::McpError;

/// The prefix of the identifier of a macro an agent wrote.
const AGENT_ID_PREFIX: &str = "agent";

/// The largest number of characters the name of a macro contributes to its
/// identifier.
///
/// The identifier of a document is a file name; the store accepts 128
/// characters at most.  The name of the macro is shortened so that the
/// prefix and the number behind it always fit.
const MAX_SLUG_LENGTH: usize = 64;

/// Build the document of a macro from the arguments of a `create_macro` call.
///
/// The anchor of the document is the first deck of the studio: a macro an
/// agent wrote is not bound to a track, and the deck it is replayed on is
/// named when the macro is applied.
pub fn build_macro(id: &str, arguments: &CreateMacroArguments) -> Result<Macro, McpError> {
    let mut events: Vec<MacroEvent> = arguments
        .steps
        .iter()
        .map(|step| {
            MacroEvent::new(
                (step.beat_offset / BEATS_PER_BAR as f64) as f32,
                step.channel.clone(),
                step.value as f32,
            )
        })
        .collect();

    // The store keeps the events in the order of their time; the replay
    // walks the list in that order.
    events.sort_by(|first, second| {
        first
            .t_bar
            .partial_cmp(&second.t_bar)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(Macro::new(
        id,
        arguments.name.clone(),
        [TrackId::default(), TrackId::default()],
        MacroAnchor::bar(Deck::A, 0.0),
        events,
    ))
}

/// The identifier of a macro an agent wrote.
///
/// The identifier follows the name of the macro, so that the user
/// recognises it in the store.  A name that is taken already gets a number
/// behind it, so that a macro of the user is never overwritten.
pub fn macro_id_for(name: &str, taken: &[String]) -> String {
    let slug = slug_of(name);
    let mut candidate = format!("{AGENT_ID_PREFIX}-{slug}");
    let mut number = 2;
    while taken.iter().any(|known| known == &candidate) {
        candidate = format!("{AGENT_ID_PREFIX}-{slug}-{number}");
        number += 1;
    }
    candidate
}

/// Write a macro an agent created into the store.
///
/// The function returns the document it wrote, so that the caller can
/// tell the agent the identifier and the name of the macro.
pub fn save_agent_macro(
    store: &MacroStore,
    arguments: &CreateMacroArguments,
) -> Result<Macro, McpError> {
    let taken: Vec<String> = store
        .list()
        .map_err(|error| backend_error("create_macro", error.to_string()))?
        .into_iter()
        .map(|summary| summary.id)
        .collect();

    let id = macro_id_for(&arguments.name, &taken);
    let macro_ = build_macro(&id, arguments)?;
    store
        .save(&macro_)
        .map_err(|error| backend_error("create_macro", error.to_string()))?;

    Ok(macro_)
}

/// The name of a macro as the part of the identifier of its document.
fn slug_of(name: &str) -> String {
    let mut slug = String::new();
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            if slug.len() < MAX_SLUG_LENGTH {
                slug.push(character.to_ascii_lowercase());
            }
        } else if !slug.ends_with('-') && slug.len() < MAX_SLUG_LENGTH {
            slug.push('-');
        }
    }

    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        "macro".to_string()
    } else {
        slug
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
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::macro_arguments::MacroStep;

    /// The arguments of a macro with one step.
    fn arguments(name: &str) -> CreateMacroArguments {
        CreateMacroArguments {
            name: name.to_string(),
            duration_beats: 16.0,
            steps: vec![MacroStep {
                beat_offset: 4.0,
                channel: "deck.0.fader".to_string(),
                value: 0.25,
            }],
        }
    }

    #[test]
    fn the_events_of_a_macro_are_given_in_bars() {
        let macro_ = build_macro("agent-test", &arguments("Test")).expect("the macro is built");
        assert_eq!(macro_.events.len(), 1);
        assert_eq!(macro_.events[0].t_bar, 1.0);
        assert_eq!(macro_.events[0].channel, "deck.0.fader");
        assert_eq!(macro_.events[0].value, 0.25);
    }

    #[test]
    fn the_events_of_a_macro_are_ordered_by_their_time() {
        let mut arguments = arguments("Test");
        arguments.steps.push(MacroStep {
            beat_offset: 0.0,
            channel: "crossfader".to_string(),
            value: 0.5,
        });

        let macro_ = build_macro("agent-test", &arguments).expect("the macro is built");
        assert_eq!(macro_.events[0].channel, "crossfader");
        assert_eq!(macro_.events[1].channel, "deck.0.fader");
    }

    #[test]
    fn the_identifier_follows_the_name_of_the_macro() {
        assert_eq!(macro_id_for("Filter sweep", &[]), "agent-filter-sweep");
        assert_eq!(
            macro_id_for("Filter sweep", &["agent-filter-sweep".to_string()]),
            "agent-filter-sweep-2"
        );
    }

    #[test]
    fn the_identifier_of_a_macro_without_a_usable_name_still_works() {
        assert_eq!(macro_id_for("***", &[]), "agent-macro");
    }

    #[test]
    fn the_identifier_stays_inside_the_limit_of_the_store() {
        let name = "a".repeat(200);
        let id = macro_id_for(&name, &[]);
        assert!(id.len() <= 128, "the identifier must fit into a file name");
    }

    #[test]
    fn the_macro_is_written_into_the_store() {
        let root = tempfile::tempdir().expect("a temporary directory");
        let store = MacroStore::new(root.path()).expect("the store opens");

        let macro_ = save_agent_macro(&store, &arguments("Sweep")).expect("the macro is saved");
        assert!(root.path().join(format!("{}.json", macro_.id)).exists());

        let listed = store.list().expect("the store is listed");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Sweep");
    }

    #[test]
    fn a_macro_of_the_user_is_never_overwritten() {
        let root = tempfile::tempdir().expect("a temporary directory");
        let store = MacroStore::new(root.path()).expect("the store opens");

        let first = save_agent_macro(&store, &arguments("Sweep")).expect("the macro is saved");
        let second = save_agent_macro(&store, &arguments("Sweep")).expect("the macro is saved");
        assert_ne!(first.id, second.id);
        assert_eq!(store.list().expect("the store is listed").len(), 2);
    }
}
