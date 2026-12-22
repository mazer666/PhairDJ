// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The contract between the schema, the shipped defaults and the Rust
//! settings struct.
//!
//! The three worlds have to describe the same settings:
//!
//!   * config/schema.json - what a settings file may contain,
//!   * config/defaults.toml - the values the application ships with,
//!   * the Rust structs - the values the application works with.
//!
//! The test checks both directions for every section and every key, so a
//! key can neither be missing in the schema nor missing in the defaults.
//!
//! The two repository files are read with include_str!, so the test needs
//! no path and cannot be pointed at a different file.

use std::collections::BTreeMap;

use phairdj_core::config::{schema::PropertyType, Schema, Settings};

/// The schema of the repository.
const SCHEMA: &str = include_str!("../../../config/schema.json");

/// The shipped defaults of the repository.
const DEFAULTS: &str = include_str!("../../../config/defaults.toml");

/// The name under which the root properties are collected.
///
/// A settings document may carry scalar properties next to its sections,
/// for example the schema version. They are compared like a section with
/// an empty name.
const ROOT_SECTION: &str = "";

/// The sections and keys of the schema.
fn schema_sections() -> BTreeMap<String, BTreeMap<String, PropertyType>> {
    let schema = Schema::from_str(SCHEMA, "config/schema.json").expect("the schema must parse");
    let mut sections: BTreeMap<String, BTreeMap<String, PropertyType>> = schema
        .sections
        .iter()
        .map(|(name, section)| {
            (
                name.clone(),
                section
                    .properties
                    .iter()
                    .map(|(key, property)| (key.clone(), property.property_type))
                    .collect(),
            )
        })
        .collect();

    sections.insert(
        ROOT_SECTION.to_string(),
        schema
            .root_properties
            .iter()
            .map(|(key, property)| (key.clone(), property.property_type))
            .collect(),
    );

    sections
}

/// The sections and keys of the shipped defaults.
fn default_sections() -> BTreeMap<String, BTreeMap<String, PropertyType>> {
    let document: toml::Value = toml::from_str(DEFAULTS).expect("the defaults must parse");
    let table = document
        .as_table()
        .expect("the defaults must be a table of sections");
    let mut sections: BTreeMap<String, BTreeMap<String, PropertyType>> = BTreeMap::new();
    let mut root: BTreeMap<String, PropertyType> = BTreeMap::new();

    for (name, value) in table {
        match value.as_table() {
            Some(section) => {
                sections.insert(
                    name.clone(),
                    section
                        .iter()
                        .map(|(key, value)| (key.clone(), type_of_value(value)))
                        .collect(),
                );
            }
            None => {
                root.insert(name.clone(), type_of_value(value));
            }
        }
    }

    if !root.is_empty() {
        sections.insert(ROOT_SECTION.to_string(), root);
    }

    sections
}

/// The sections and keys of the Rust settings struct.
fn rust_sections() -> BTreeMap<String, BTreeMap<String, PropertyType>> {
    let document = Settings::default()
        .to_toml_value()
        .expect("the settings must serialise");
    let table = document
        .as_table()
        .expect("the settings must be a table of sections");
    let mut sections: BTreeMap<String, BTreeMap<String, PropertyType>> = BTreeMap::new();
    let mut root: BTreeMap<String, PropertyType> = BTreeMap::new();

    for (name, value) in table {
        match value.as_table() {
            Some(section) => {
                sections.insert(
                    name.clone(),
                    section
                        .iter()
                        .map(|(key, value)| (key.clone(), type_of_value(value)))
                        .collect(),
                );
            }
            None => {
                root.insert(name.clone(), type_of_value(value));
            }
        }
    }

    if !root.is_empty() {
        sections.insert(ROOT_SECTION.to_string(), root);
    }

    sections
}

/// The schema type a TOML value corresponds to.
fn type_of_value(value: &toml::Value) -> PropertyType {
    match value {
        toml::Value::Integer(_) => PropertyType::Integer,
        toml::Value::Float(_) => PropertyType::Number,
        toml::Value::String(_) => PropertyType::String,
        toml::Value::Boolean(_) => PropertyType::Boolean,
        toml::Value::Array(items) => {
            assert!(
                items
                    .iter()
                    .all(|item| matches!(item, toml::Value::String(_))),
                "the settings only use arrays of strings"
            );
            PropertyType::StringArray
        }
        other => panic!("the settings do not use the TOML type {other:?}"),
    }
}

/// Does a value of the Rust side satisfy the type of the schema?
fn types_are_compatible(schema_type: PropertyType, value_type: PropertyType) -> bool {
    match schema_type {
        PropertyType::Number => matches!(value_type, PropertyType::Integer | PropertyType::Number),
        other => other == value_type,
    }
}

#[test]
fn every_section_of_the_schema_exists_in_the_defaults() {
    let schema = schema_sections();
    let defaults = default_sections();
    for section in schema.keys() {
        assert!(
            defaults.contains_key(section),
            "the section '{section}' of the schema is missing in config/defaults.toml"
        );
    }
}

#[test]
fn every_section_of_the_defaults_exists_in_the_schema() {
    let schema = schema_sections();
    let defaults = default_sections();
    for section in defaults.keys() {
        assert!(
            schema.contains_key(section),
            "the section '{section}' of config/defaults.toml is missing in the schema"
        );
    }
}

#[test]
fn every_key_of_the_schema_exists_in_the_defaults() {
    let schema = schema_sections();
    let defaults = default_sections();
    for (section, keys) in &schema {
        let default_keys = defaults
            .get(section)
            .unwrap_or_else(|| panic!("the section '{section}' is missing in the defaults"));
        for key in keys.keys() {
            assert!(
                default_keys.contains_key(key),
                "the key '{section}.{key}' of the schema is missing in config/defaults.toml"
            );
        }
    }
}

#[test]
fn every_key_of_the_defaults_exists_in_the_schema() {
    let schema = schema_sections();
    let defaults = default_sections();
    for (section, keys) in &defaults {
        let schema_keys = schema
            .get(section)
            .unwrap_or_else(|| panic!("the section '{section}' is missing in the schema"));
        for key in keys.keys() {
            assert!(
                schema_keys.contains_key(key),
                "the key '{section}.{key}' of config/defaults.toml is missing in the schema"
            );
        }
    }
}

#[test]
fn every_section_of_the_schema_exists_in_the_rust_settings() {
    let schema = schema_sections();
    let rust = rust_sections();
    for section in schema.keys() {
        assert!(
            rust.contains_key(section),
            "the section '{section}' of the schema is missing in the Rust settings"
        );
    }
}

#[test]
fn every_section_of_the_rust_settings_exists_in_the_schema() {
    let schema = schema_sections();
    let rust = rust_sections();
    for section in rust.keys() {
        assert!(
            schema.contains_key(section),
            "the section '{section}' of the Rust settings is missing in the schema"
        );
    }
}

#[test]
fn every_key_of_the_schema_exists_in_the_rust_settings() {
    let schema = schema_sections();
    let rust = rust_sections();
    for (section, keys) in &schema {
        let rust_keys = rust
            .get(section)
            .unwrap_or_else(|| panic!("the section '{section}' is missing in the Rust settings"));
        for key in keys.keys() {
            assert!(
                rust_keys.contains_key(key),
                "the key '{section}.{key}' of the schema is missing in the Rust settings"
            );
        }
    }
}

#[test]
fn every_key_of_the_rust_settings_exists_in_the_schema() {
    let schema = schema_sections();
    let rust = rust_sections();
    for (section, keys) in &rust {
        let schema_keys = schema
            .get(section)
            .unwrap_or_else(|| panic!("the section '{section}' is missing in the schema"));
        for key in keys.keys() {
            assert!(
                schema_keys.contains_key(key),
                "the key '{section}.{key}' of the Rust settings is missing in the schema"
            );
        }
    }
}

#[test]
fn the_types_of_the_rust_settings_match_the_schema() {
    let schema = schema_sections();
    let rust = rust_sections();
    for (section, keys) in &rust {
        let schema_keys = schema
            .get(section)
            .expect("the section must exist in the schema");
        for (key, value_type) in keys {
            let schema_type = schema_keys
                .get(key)
                .unwrap_or_else(|| panic!("the key '{section}.{key}' must exist in the schema"));
            assert!(
                types_are_compatible(*schema_type, *value_type),
                "the key '{section}.{key}' has the type {value_type:?} in Rust,
                but the schema demands {schema_type:?}"
            );
        }
    }
}

#[test]
fn the_shipped_defaults_are_valid_against_the_shipped_schema() {
    let schema = Schema::from_str(SCHEMA, "config/schema.json").expect("the schema must parse");
    let document: toml::Value = toml::from_str(DEFAULTS).expect("the defaults must parse");

    let violations = phairdj_core::config::schema::validate_document(
        &document,
        &schema,
        "config/defaults.toml",
        phairdj_core::config::ValidationMode::Complete,
    );
    assert!(
        violations.is_empty(),
        "config/defaults.toml does not match config/schema.json: {violations:?}"
    );
}

#[test]
fn the_rust_settings_are_valid_against_the_shipped_schema() {
    let schema = Schema::from_str(SCHEMA, "config/schema.json").expect("the schema must parse");
    let document = Settings::default()
        .to_toml_value()
        .expect("the settings must serialise");

    let violations = phairdj_core::config::schema::validate_document(
        &document,
        &schema,
        "the Rust settings",
        phairdj_core::config::ValidationMode::Complete,
    );
    assert!(
        violations.is_empty(),
        "the Rust settings do not match config/schema.json: {violations:?}"
    );
}
