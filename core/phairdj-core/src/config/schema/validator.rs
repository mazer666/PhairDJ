// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The validator that checks a settings document against the schema.
//!
//! The rules live in the schema model (see the parent module); this module
//! only decides whether a document satisfies them and reports every
//! violation it finds.

use toml::Value as Toml;

use crate::Error;

use super::{Property, PropertyType, Schema, Section};

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// How strictly a document is checked against the schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationMode {
    /// Every section and every property must be present.
    ///
    /// This is the mode for a complete settings document, for example the
    /// shipped defaults.toml or a settings struct written back to disk.
    Complete,
    /// Only the entries that are present are checked.
    ///
    /// This is the mode for a partial user file: missing keys are legal,
    /// unknown keys are not.
    Sparse,
}

/// One violated rule of the schema.
#[derive(Debug, Clone, PartialEq)]
pub struct SchemaViolation {
    /// The file the violation was found in.
    pub file: String,
    /// The dotted key of the offending entry, for example library.backup_count.
    pub key: String,
    /// What the schema expects.
    pub expected: String,
    /// What the document actually contains.
    pub found: String,
}

impl std::fmt::Display for SchemaViolation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}: key '{}' expects {}, but found {}",
            self.file, self.key, self.expected, self.found
        )
    }
}

impl SchemaViolation {
    /// Turn the violation into a project error.
    pub fn into_error(self) -> Error {
        Error::Schema {
            file: self.file,
            key: self.key,
            expected: self.expected,
            found: self.found,
        }
    }
}

/// Check a settings document against the schema.
///
/// All violations are collected, so the caller can report more than the
/// first problem.  The order of the returned violations is stable.
pub fn validate_document(
    document: &Toml,
    schema: &Schema,
    file: &str,
    mode: ValidationMode,
) -> Vec<SchemaViolation> {
    let mut violations = Vec::new();

    let table = match document {
        Toml::Table(table) => table,
        other => {
            violations.push(SchemaViolation {
                file: file.to_string(),
                key: "<document>".to_string(),
                expected: "a table of settings sections".to_string(),
                found: describe_toml(other).to_string(),
            });
            return violations;
        }
    };

    for (section_name, section_value) in table {
        // A root property is a scalar in the root of the document, for
        // example the schema version. It is not a section.
        if let Some(property) = schema.root_properties.get(section_name) {
            validate_property(property, section_value, section_name, file, &mut violations);
            continue;
        }

        let Some(section) = schema.section(section_name) else {
            violations.push(SchemaViolation {
                file: file.to_string(),
                key: section_name.clone(),
                expected: format!(
                    "a known section (one of {})",
                    join_or(&schema.section_names())
                ),
                found: format!("the unknown section '{section_name}'"),
            });
            continue;
        };

        let section_table = match section_value {
            Toml::Table(section_table) => section_table,
            other => {
                violations.push(SchemaViolation {
                    file: file.to_string(),
                    key: section_name.clone(),
                    expected: "a table of settings".to_string(),
                    found: describe_toml(other).to_string(),
                });
                continue;
            }
        };

        for (key, value) in section_table {
            let dotted = format!("{section_name}.{key}");
            let Some(property) = section.properties.get(key) else {
                violations.push(SchemaViolation {
                    file: file.to_string(),
                    key: dotted,
                    expected: format!(
                        "a known property of the section '{section_name}' (one of {})",
                        join_or(&property_names(section))
                    ),
                    found: format!("the unknown property '{key}'"),
                });
                continue;
            };
            validate_property(property, value, &dotted, file, &mut violations);
        }

        if mode == ValidationMode::Complete {
            for key in section.properties.keys() {
                if !section_table.contains_key(key) {
                    violations.push(SchemaViolation {
                        file: file.to_string(),
                        key: format!("{section_name}.{key}"),
                        expected: format!("the property '{key}' to be present"),
                        found: "a missing property".to_string(),
                    });
                }
            }
            for key in &section.required {
                if !section_table.contains_key(key) {
                    violations.push(SchemaViolation {
                        file: file.to_string(),
                        key: format!("{section_name}.{key}"),
                        expected: format!("the property '{key}' to be present"),
                        found: "a missing property".to_string(),
                    });
                }
            }
        }
    }

    if mode == ValidationMode::Complete {
        for name in schema.root_properties.keys() {
            if !table.contains_key(name) {
                violations.push(SchemaViolation {
                    file: file.to_string(),
                    key: name.clone(),
                    expected: format!("the property '{name}' to be present"),
                    found: "a missing property".to_string(),
                });
            }
        }
        for name in schema.sections.keys() {
            if !table.contains_key(name) {
                violations.push(SchemaViolation {
                    file: file.to_string(),
                    key: name.clone(),
                    expected: format!("the section '{name}' to be present"),
                    found: "a missing section".to_string(),
                });
            }
        }
    }

    violations
}

/// The names of the properties of a section.
fn property_names(section: &Section) -> Vec<&str> {
    section.properties.keys().map(String::as_str).collect()
}

/// Check one property value against its schema description.
fn validate_property(
    property: &Property,
    value: &Toml,
    dotted_key: &str,
    file: &str,
    violations: &mut Vec<SchemaViolation>,
) {
    if !type_matches(property.property_type, value) {
        violations.push(SchemaViolation {
            file: file.to_string(),
            key: dotted_key.to_string(),
            expected: property.property_type.describe().to_string(),
            found: describe_toml(value).to_string(),
        });
        return;
    }

    if property.format.as_deref() == Some("uri") {
        if let Toml::String(text) = value {
            if !text.contains("://") {
                violations.push(SchemaViolation {
                    file: file.to_string(),
                    key: dotted_key.to_string(),
                    expected: "an absolute URI".to_string(),
                    found: format!("the string '{text}'"),
                });
            }
        }
    }

    if let (Some(minimum), Some(maximum)) = (property.minimum, property.maximum) {
        if let Some(number) = numeric_value(value) {
            if number < minimum || number > maximum {
                violations.push(SchemaViolation {
                    file: file.to_string(),
                    key: dotted_key.to_string(),
                    expected: format!("a number between {minimum} and {maximum}"),
                    found: format!("the number {number}"),
                });
            }
        }
    }

    if let Some(allowed) = &property.allowed_values {
        let serialised = serde_json::to_value(value).ok();
        let matches = serialised
            .as_ref()
            .map(|value| allowed.iter().any(|candidate| candidate == value))
            .unwrap_or(false);
        if !matches {
            let rendered = allowed
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            violations.push(SchemaViolation {
                file: file.to_string(),
                key: dotted_key.to_string(),
                expected: format!("one of the allowed values [{rendered}]"),
                found: match serialised {
                    Some(value) => value.to_string(),
                    None => describe_toml(value).to_string(),
                },
            });
        }
    }
}

/// Does the value have the type the schema demands?
fn type_matches(property_type: PropertyType, value: &Toml) -> bool {
    match property_type {
        PropertyType::Integer => matches!(value, Toml::Integer(_)),
        PropertyType::Number => matches!(value, Toml::Integer(_) | Toml::Float(_)),
        PropertyType::String => matches!(value, Toml::String(_)),
        PropertyType::Boolean => matches!(value, Toml::Boolean(_)),
        PropertyType::StringArray => match value {
            Toml::Array(items) => items.iter().all(|item| matches!(item, Toml::String(_))),
            _ => false,
        },
    }
}

/// The numeric content of a value, if it has one.
fn numeric_value(value: &Toml) -> Option<f64> {
    match value {
        Toml::Integer(number) => Some(*number as f64),
        Toml::Float(number) => Some(*number),
        _ => None,
    }
}

/// The name of the TOML type of a value.
fn describe_toml(value: &Toml) -> &'static str {
    match value {
        Toml::String(_) => "a string",
        Toml::Integer(_) => "an integer",
        Toml::Float(_) => "a float",
        Toml::Boolean(_) => "a boolean",
        Toml::Datetime(_) => "a datetime",
        Toml::Array(_) => "an array",
        Toml::Table(_) => "a table",
    }
}

/// Render a list of names for an error message.
fn join_or(names: &[&str]) -> String {
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    }
}
