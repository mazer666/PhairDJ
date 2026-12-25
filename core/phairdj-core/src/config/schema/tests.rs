// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Tests of the settings schema validator.

use super::*;
use toml::Value as Toml;

/// The shipped defaults, read at compile time.
const DEFAULTS: &str = include_str!("../../../../../config/defaults.toml");

/// The schema of the repository.
const SCHEMA: &str = include_str!("../../../../../config/schema.json");

/// Parse a TOML document for a test.
fn document(text: &str) -> Toml {
    toml::from_str(text).expect("the test document must be valid TOML")
}

/// The schema of the repository.
fn repository_schema() -> Schema {
    Schema::from_str(SCHEMA, "config/schema.json").expect("the schema must parse")
}

#[test]
fn the_embedded_schema_parses() {
    let schema = Schema::embedded().expect("the embedded schema must parse");
    assert!(!schema.sections.is_empty());
}

#[test]
fn the_embedded_schema_names_the_shipped_sections() {
    let schema = Schema::embedded().expect("the embedded schema must parse");
    assert_eq!(
        schema.section_names(),
        vec!["audio", "library", "lyrics", "mixer", "network", "platter", "stems", "ui"]
    );
}

#[test]
fn a_missing_section_is_reported() {
    let schema = repository_schema();
    let document = document("[audio]\nbuffer_size = 128\n");

    let violations = validate_document(
        &document,
        &schema,
        "settings.toml",
        ValidationMode::Complete,
    );
    assert!(!violations.is_empty());
    let violation = violations
        .iter()
        .find(|violation| violation.key == "library")
        .expect("the missing section must be reported");
    assert!(violation.found.contains("missing section"), "{violation}");
}

#[test]
fn a_missing_property_is_reported() {
    let schema = repository_schema();
    let document = document("[audio]\nbuffer_size = 128\n[library]\nbackup_count = 3\n");

    let violations = validate_document(
        &document,
        &schema,
        "settings.toml",
        ValidationMode::Complete,
    );
    assert!(!violations.is_empty());
    let violation = violations
        .iter()
        .find(|violation| violation.key == "library.music_root")
        .expect("the missing property must be reported");
    assert!(violation.found.contains("missing property"), "{violation}");
}

#[test]
fn a_wrong_type_is_reported() {
    let schema = repository_schema();
    let document = document("[audio]\nbuffer_size = \"big\"\n");

    let violations = validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
    assert_eq!(violations.len(), 1);
    let violation = &violations[0];
    assert_eq!(violation.key, "audio.buffer_size");
    assert_eq!(violation.expected, "integer");
    assert!(violation.found.contains("string"), "{violation}");
}

#[test]
fn a_value_outside_the_bounds_is_reported() {
    let schema = repository_schema();
    let document = document("[library]\nbackup_count = 99\n");

    let violations = validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].key, "library.backup_count");
    assert!(violations[0].expected.contains("between"), "{violations:?}");
}

#[test]
fn a_value_outside_the_enumeration_is_reported() {
    let schema = repository_schema();
    let document = document("[ui]\ntarget_fps = 144\n");

    let violations = validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].key, "ui.target_fps");
    assert!(
        violations[0].expected.contains("allowed values"),
        "{violations:?}"
    );
}

#[test]
fn an_unknown_key_is_reported() {
    let schema = repository_schema();
    let document = document("[library]\nbackup_counts = 3\n");

    let violations = validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].key, "library.backup_counts");
    assert!(
        violations[0].found.contains("unknown property"),
        "{violations:?}"
    );
}

#[test]
fn an_unknown_section_is_reported() {
    let schema = repository_schema();
    let document = document("[nonsense]\nvalue = 3\n");

    let violations = validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].key, "nonsense");
    assert!(
        violations[0].found.contains("unknown section"),
        "{violations:?}"
    );
}

#[test]
fn a_sparse_document_is_accepted() {
    let schema = repository_schema();
    let document = document("[audio]\nbuffer_size = 256\n");

    let violations = validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
    assert!(violations.is_empty(), "{violations:?}");
}

#[test]
fn a_string_that_is_not_a_uri_is_reported() {
    let schema = repository_schema();
    let document = document("[lyrics]\nonline_service_url = \"not a uri\"\n");

    let violations = validate_document(&document, &schema, "settings.toml", ValidationMode::Sparse);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].key, "lyrics.online_service_url");
    assert!(violations[0].expected.contains("URI"), "{violations:?}");
}

#[test]
fn an_unsupported_schema_keyword_is_reported() {
    let text = r#"{
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "audio": {
                "type": "object",
                "additionalProperties": false,
                "allOf": [],
                "properties": {}
            }
        }
    }"#;
    let err = Schema::from_str(text, "broken.json").expect_err("must fail");
    assert!(err.to_string().contains("allOf"), "{err}");
}

#[test]
fn an_unsupported_property_type_is_reported() {
    let text = r#"{
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "audio": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "buffer_size": { "type": "null" }
                }
            }
        }
    }"#;
    let err = Schema::from_str(text, "broken.json").expect_err("must fail");
    assert!(
        err.to_string().contains("unsupported property type"),
        "{err}"
    );
}

#[test]
fn the_shipped_defaults_are_complete_against_the_shipped_schema() {
    let schema = repository_schema();
    let defaults = document(DEFAULTS);

    let violations = validate_document(
        &defaults,
        &schema,
        "config/defaults.toml",
        ValidationMode::Complete,
    );
    assert!(violations.is_empty(), "{violations:?}");
}
