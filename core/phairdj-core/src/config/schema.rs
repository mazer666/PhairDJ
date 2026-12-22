// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! A narrow JSON-schema validator for the PhairDJ settings schema.
//!
//! The schema in config/schema.json is controlled by this repository, so this
//! module implements exactly the subset of JSON Schema that the file uses:
//!
//!   * a top-level object with named sections,
//!   * closed sections (additionalProperties: false) with named properties,
//!   * scalar property types (integer, number, string, boolean),
//!   * arrays of strings,
//!   * enumerations, numeric bounds and the uri format.
//!
//! Any construct that the shipped schema does not use is reported as an
//! error instead of being silently ignored, so the schema cannot grow
//! features the validator does not enforce.
//!
//! The schema is embedded at compile time (see EMBEDDED_SCHEMA) because the
//! user settings file has to be validated at runtime without the user having
//! to point the application at a schema file.

mod validator;

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value as Json;

use crate::{Error, Result};

// ---------------------------------------------------------------------------
// Embedded schema
// ---------------------------------------------------------------------------

/// The settings schema from config/schema.json, embedded at compile time.
///
/// The path is relative to this file
/// (core/phairdj-core/src/config/schema.rs), so the embedded copy can never
/// drift away from the file in the repository.
pub const EMBEDDED_SCHEMA: &str = include_str!("../../../../config/schema.json");

/// The file name used in diagnostics when the embedded schema is the source.
pub const EMBEDDED_SCHEMA_NAME: &str = "config/schema.json";

// ---------------------------------------------------------------------------
// Schema model
// ---------------------------------------------------------------------------

/// The property types the settings schema uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyType {
    /// A whole number.
    Integer,
    /// A number, integral or fractional.
    Number,
    /// A text value.
    String,
    /// A yes/no value.
    Boolean,
    /// A list of text values.
    StringArray,
}

impl PropertyType {
    /// Human readable name of the type, used in error messages.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Integer => "integer",
            Self::Number => "number",
            Self::String => "string",
            Self::Boolean => "boolean",
            Self::StringArray => "array of strings",
        }
    }

    fn parse(value: &Json, context: &str) -> Result<Self> {
        match value.as_str() {
            Some("integer") => Ok(Self::Integer),
            Some("number") => Ok(Self::Number),
            Some("string") => Ok(Self::String),
            Some("boolean") => Ok(Self::Boolean),
            Some("array") => Ok(Self::StringArray),
            Some(other) => Err(Error::Settings(format!(
                "{context}: unsupported property type '{other}'"
            ))),
            None => Err(Error::Settings(format!(
                "{context}: the property type must be a string"
            ))),
        }
    }
}

/// One named property of a section.
#[derive(Debug, Clone)]
pub struct Property {
    /// The key inside the section.
    pub name: String,
    /// The expected value type.
    pub property_type: PropertyType,
    /// The closed list of allowed values, if the schema defines one.
    pub allowed_values: Option<Vec<Json>>,
    /// The lowest allowed numeric value.
    pub minimum: Option<f64>,
    /// The highest allowed numeric value.
    pub maximum: Option<f64>,
    /// The value format the schema demands (uri), if any.
    pub format: Option<String>,
}

/// One named section (a TOML table) of the settings.
#[derive(Debug, Clone)]
pub struct Section {
    /// The section name, for example "library".
    pub name: String,
    /// The properties the section accepts.
    pub properties: BTreeMap<String, Property>,
    /// The properties that must be present.
    pub required: Vec<String>,
}

/// The parsed settings schema.
#[derive(Debug, Clone)]
pub struct Schema {
    /// The sections of the settings document.
    pub sections: BTreeMap<String, Section>,
    /// The properties that live directly in the root of the document.
    ///
    /// A root property is a scalar, for example the schema version. A
    /// section is a table of properties.
    pub root_properties: BTreeMap<String, Property>,
}

/// Keywords the validator understands in a section or property object.
const KNOWN_PROPERTY_KEYWORDS: &[&str] = &[
    "type",
    "enum",
    "minimum",
    "maximum",
    "items",
    "format",
    "description",
    "title",
    "default",
];

/// Keywords the validator understands in a section object.
const KNOWN_SECTION_KEYWORDS: &[&str] = &[
    "type",
    "additionalProperties",
    "properties",
    "required",
    "description",
    "title",
];

/// Keywords the validator understands in the schema root.
const KNOWN_ROOT_KEYWORDS: &[&str] = &[
    "$schema",
    "$id",
    "title",
    "description",
    "type",
    "additionalProperties",
    "properties",
    "required",
];

impl Schema {
    /// Parse a schema from a JSON document.
    pub fn from_json(document: &Json, file: &str) -> Result<Self> {
        let root = document.as_object().ok_or_else(|| {
            Error::Settings(format!("{file}: the schema root must be a JSON object"))
        })?;

        for keyword in root.keys() {
            if !KNOWN_ROOT_KEYWORDS.contains(&keyword.as_str()) {
                return Err(Error::Settings(format!(
                    "{file}: unsupported schema keyword '{keyword}'"
                )));
            }
        }

        match root.get("type").and_then(Json::as_str) {
            Some("object") => {}
            Some(other) => {
                return Err(Error::Settings(format!(
                    "{file}: unsupported root type '{other}', expected 'object'"
                )))
            }
            None => {
                return Err(Error::Settings(format!(
                    "{file}: the schema root must declare the type 'object'"
                )))
            }
        }

        match root.get("additionalProperties") {
            Some(Json::Bool(false)) => {}
            Some(_) => {
                return Err(Error::Settings(format!(
                    "{file}: unsupported additionalProperties value, expected false"
                )))
            }
            None => {}
        }

        let properties = root
            .get("properties")
            .and_then(Json::as_object)
            .ok_or_else(|| {
                Error::Settings(format!("{file}: the schema root must declare 'properties'"))
            })?;

        let mut sections = BTreeMap::new();
        let mut root_properties = BTreeMap::new();
        for (name, property_json) in properties {
            if property_json.get("type").and_then(Json::as_str) == Some("object") {
                let section = parse_section(name, property_json, file)?;
                sections.insert(name.clone(), section);
            } else {
                let property = parse_property(name, property_json, file)?;
                root_properties.insert(name.clone(), property);
            }
        }

        Ok(Self {
            sections,
            root_properties,
        })
    }

    /// Parse a schema from JSON text.
    pub fn from_str(text: &str, file: &str) -> Result<Self> {
        let document: Json = serde_json::from_str(text)
            .map_err(|e| Error::Settings(format!("{file}: invalid JSON schema: {e}")))?;
        Self::from_json(&document, file)
    }

    /// Read and parse a schema from disk.
    pub fn from_path(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::from_str(&text, &path.display().to_string())
    }

    /// The schema that ships with the repository, embedded at compile time.
    pub fn embedded() -> Result<Self> {
        Self::from_str(EMBEDDED_SCHEMA, EMBEDDED_SCHEMA_NAME)
    }

    /// Look up one section.
    pub fn section(&self, name: &str) -> Option<&Section> {
        self.sections.get(name)
    }

    /// The names of all sections.
    pub fn section_names(&self) -> Vec<&str> {
        self.sections.keys().map(String::as_str).collect()
    }
}

/// Parse one section object of the schema.
fn parse_section(name: &str, document: &Json, file: &str) -> Result<Section> {
    let context = format!("{file}: section '{name}'");
    let object = document
        .as_object()
        .ok_or_else(|| Error::Settings(format!("{context} must be a JSON object")))?;

    for keyword in object.keys() {
        if !KNOWN_SECTION_KEYWORDS.contains(&keyword.as_str()) {
            return Err(Error::Settings(format!(
                "{context}: unsupported schema keyword '{keyword}'"
            )));
        }
    }

    match object.get("type").and_then(Json::as_str) {
        Some("object") => {}
        Some(other) => {
            return Err(Error::Settings(format!(
                "{context}: unsupported type '{other}', expected 'object'"
            )))
        }
        None => {
            return Err(Error::Settings(format!(
                "{context}: the section must declare the type 'object'"
            )))
        }
    }

    match object.get("additionalProperties") {
        Some(Json::Bool(false)) => {}
        Some(_) => {
            return Err(Error::Settings(format!(
                "{context}: unsupported additionalProperties value, expected false"
            )))
        }
        None => {
            return Err(Error::Settings(format!(
                "{context}: the section must declare additionalProperties: false"
            )))
        }
    }

    let properties_json = object
        .get("properties")
        .and_then(Json::as_object)
        .ok_or_else(|| Error::Settings(format!("{context} must declare 'properties'")))?;

    let mut properties = BTreeMap::new();
    for (property_name, property_json) in properties_json {
        let property = parse_property(property_name, property_json, file)?;
        properties.insert(property_name.clone(), property);
    }

    let required = match object.get("required") {
        Some(Json::Array(items)) => {
            let mut names = Vec::with_capacity(items.len());
            for item in items {
                let item_name = item.as_str().ok_or_else(|| {
                    Error::Settings(format!("{context}: 'required' must contain strings"))
                })?;
                names.push(item_name.to_string());
            }
            names
        }
        Some(_) => {
            return Err(Error::Settings(format!(
                "{context}: 'required' must be an array of strings"
            )))
        }
        None => Vec::new(),
    };

    Ok(Section {
        name: name.to_string(),
        properties,
        required,
    })
}

/// Parse one property object of the schema.
fn parse_property(name: &str, document: &Json, file: &str) -> Result<Property> {
    let context = format!("{file}: property '{name}'");
    let object = document
        .as_object()
        .ok_or_else(|| Error::Settings(format!("{context} must be a JSON object")))?;

    for keyword in object.keys() {
        if !KNOWN_PROPERTY_KEYWORDS.contains(&keyword.as_str()) {
            return Err(Error::Settings(format!(
                "{context}: unsupported schema keyword '{keyword}'"
            )));
        }
    }

    let type_json = object
        .get("type")
        .ok_or_else(|| Error::Settings(format!("{context} must declare a 'type'")))?;
    let property_type = PropertyType::parse(type_json, &context)?;

    if property_type == PropertyType::StringArray {
        let items = object.get("items").ok_or_else(|| {
            Error::Settings(format!("{context} must declare the 'items' of the array"))
        })?;
        let item_type = items.get("type").and_then(Json::as_str).ok_or_else(|| {
            Error::Settings(format!(
                "{context}: the array 'items' must declare a 'type'"
            ))
        })?;
        if item_type != "string" {
            return Err(Error::Settings(format!(
                "{context}: unsupported array item type '{item_type}', expected 'string'"
            )));
        }
    } else if object.contains_key("items") {
        return Err(Error::Settings(format!(
            "{context}: 'items' is only supported for arrays"
        )));
    }

    let allowed_values = match object.get("enum") {
        Some(Json::Array(items)) => Some(items.clone()),
        Some(_) => {
            return Err(Error::Settings(format!(
                "{context}: 'enum' must be an array of values"
            )))
        }
        None => None,
    };

    let minimum = parse_bound(object.get("minimum"), &context, "minimum")?;
    let maximum = parse_bound(object.get("maximum"), &context, "maximum")?;

    if let (Some(low), Some(high)) = (minimum, maximum) {
        if low > high {
            return Err(Error::Settings(format!(
                "{context}: the minimum {low} is greater than the maximum {high}"
            )));
        }
    }

    let format = match object.get("format") {
        Some(Json::String(value)) => {
            if value != "uri" {
                return Err(Error::Settings(format!(
                    "{context}: unsupported format '{value}', expected 'uri'"
                )));
            }
            Some(value.clone())
        }
        Some(_) => {
            return Err(Error::Settings(format!(
                "{context}: 'format' must be a string"
            )))
        }
        None => None,
    };

    Ok(Property {
        name: name.to_string(),
        property_type,
        allowed_values,
        minimum,
        maximum,
        format,
    })
}

/// Parse a numeric bound of the schema.
fn parse_bound(value: Option<&Json>, context: &str, keyword: &str) -> Result<Option<f64>> {
    match value {
        None => Ok(None),
        Some(Json::Number(number)) => number
            .as_f64()
            .map(Some)
            .ok_or_else(|| Error::Settings(format!("{context}: '{keyword}' must be a number"))),
        Some(_) => Err(Error::Settings(format!(
            "{context}: '{keyword}' must be a number"
        ))),
    }
}

// The validation rules are implemented in the validator module.
pub use validator::{validate_document, SchemaViolation, ValidationMode};

#[cfg(test)]
mod tests;
