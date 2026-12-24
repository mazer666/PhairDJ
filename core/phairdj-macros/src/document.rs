// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! document.rs — the JSON document of a macro.
//!
//! Requirements: MACRO-002 (macro storage format), MACRO-008 (fidelity
//! and portability).
//!
//! The document is the portable face of a macro: a plain JSON text that a
//! user can read, change in a text editor and import again.  The module
//! owns three things:
//!
//!   * the version check — a document that declares a version this build
//!     does not know is refused with a named error (MACRO-002 criterion 2),
//!   * the migration path — the place where a document of an older
//!     version is lifted to the current one,
//!   * the rendering — a stable, indented text with a trailing newline,
//!     so that a file that is written twice does not change.

use serde_json::Value;

use crate::config::SCHEMA_VERSION;
use crate::{Macro, MacroError, Result};

/// Parse a macro document.
///
/// The document is checked for its schema version before it is read, so
/// that a document of an unknown version is refused with a named error
/// instead of a parse error.
pub fn parse_macro(text: &str) -> Result<Macro> {
    let document: Value = serde_json::from_str(text)?;
    migrate_document(document)
}

/// Render a macro as the text of its document.
pub fn render_macro(macro_: &Macro) -> Result<String> {
    let mut text = serde_json::to_string_pretty(macro_)?;
    text.push('\n');
    Ok(text)
}

/// Lift a document to the current schema version and read it.
fn migrate_document(document: Value) -> Result<Macro> {
    let version = read_schema_version(&document)?;
    let document = match version {
        SCHEMA_VERSION => document,
        newer if newer > SCHEMA_VERSION => {
            return Err(MacroError::UnsupportedVersion {
                found: newer,
                supported: SCHEMA_VERSION,
            })
        }
        older => migrate_older(older, document)?,
    };
    Ok(serde_json::from_value(document)?)
}

/// Read the schema version of a document.
fn read_schema_version(document: &Value) -> Result<u32> {
    match document.get("schema_version") {
        None => Err(MacroError::MissingSchemaVersion),
        Some(Value::Number(number)) => number
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or(MacroError::InvalidSchemaVersion),
        Some(_) => Err(MacroError::InvalidSchemaVersion),
    }
}

/// Migrate a document of an older version.
///
/// No version older than 1 exists today.  Every new revision of the
/// format adds its step here; the refused version is named in the error
/// so that the user knows which document needs attention.
fn migrate_older(version: u32, _document: Value) -> Result<Value> {
    Err(MacroError::MigrationUnavailable {
        found: version,
        supported: SCHEMA_VERSION,
    })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use phairdj_core::TrackId;

    use super::*;
    use crate::{MacroAnchor, MacroEvent};

    fn sample() -> Macro {
        Macro::new(
            "macro-1",
            "Beat Drop",
            [TrackId::new(), TrackId::new()],
            MacroAnchor::bar(phairdj_core::types::Deck::A, 8.0),
            vec![MacroEvent::new(0.0, "deck.A.fader", 1.0)],
        )
    }

    #[test]
    fn a_macro_survives_the_round_trip() {
        let macro_ = sample();
        let text = render_macro(&macro_).expect("the document is rendered");
        let back = parse_macro(&text).expect("the document is read");
        assert_eq!(back, macro_);
    }

    #[test]
    fn the_document_names_the_fields_the_requirement_asks_for() {
        let text = render_macro(&sample()).expect("the document is rendered");
        for field in [
            "\"schema_version\"",
            "\"id\"",
            "\"name\"",
            "\"tracks\"",
            "\"anchor\"",
            "\"duration_bars\"",
            "\"events\"",
        ] {
            assert!(text.contains(field), "the document misses {field}");
        }
    }

    #[test]
    fn the_document_is_indented_and_ends_with_a_newline() {
        let text = render_macro(&sample()).expect("the document is rendered");
        assert!(text.contains('\n'));
        assert!(text.ends_with('\n'));
        assert!(text.lines().any(|line| line.starts_with("  ")));
    }

    #[test]
    fn a_document_without_a_version_is_refused() {
        let error = parse_macro("{\"id\": \"macro-1\"}").expect_err("no version");
        assert!(matches!(error, MacroError::MissingSchemaVersion));
    }

    #[test]
    fn a_document_with_a_future_version_is_refused() {
        let text = "{\"schema_version\": 99, \"id\": \"macro-1\"}";
        let error = parse_macro(text).expect_err("a future version");
        assert!(matches!(
            error,
            MacroError::UnsupportedVersion {
                found: 99,
                supported: 1
            }
        ));
    }

    #[test]
    fn a_document_with_an_older_version_is_refused_with_the_migration_error() {
        let text = "{\"schema_version\": 0, \"id\": \"macro-1\"}";
        let error = parse_macro(text).expect_err("an older version");
        assert!(matches!(
            error,
            MacroError::MigrationUnavailable {
                found: 0,
                supported: 1
            }
        ));
    }

    #[test]
    fn a_version_that_is_not_a_number_is_refused() {
        let text = "{\"schema_version\": \"one\", \"id\": \"macro-1\"}";
        let error = parse_macro(text).expect_err("not a number");
        assert!(matches!(error, MacroError::InvalidSchemaVersion));
    }

    #[test]
    fn a_broken_document_is_refused() {
        let error = parse_macro("{").expect_err("not JSON");
        assert!(matches!(error, MacroError::Json(_)));
    }

    #[test]
    fn a_document_with_an_unknown_field_is_refused() {
        let text = r#"{"schema_version":1,"id":"m","name":"n","tracks":["00000000-0000-0000-0000-000000000000","00000000-0000-0000-0000-000000000001"],"anchor":{"kind":"bar","deck":"A","bar_offset":0.0},"duration_bars":0.0,"events":[],"surprise":1}"#;
        let error = parse_macro(text).expect_err("an unknown field");
        assert!(matches!(error, MacroError::Json(_)));
    }

    #[test]
    fn an_edited_document_is_read_without_a_loss() {
        let macro_ = sample();
        let text = render_macro(&macro_).expect("the document is rendered");
        let edited = text.replace("\"Beat Drop\"", "\"Beat Drop (edited)\"");
        let back = parse_macro(&edited).expect("the edited document is read");
        assert_eq!(back.name, "Beat Drop (edited)");
        assert_eq!(back.events, macro_.events);
    }
}
