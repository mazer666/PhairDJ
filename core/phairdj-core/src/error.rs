// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
/// Project-wide error type.
///
/// Each sub-crate wraps its own domain errors into a variant here so the
/// application layer can handle them uniformly.  The `#[from]` attribute on
/// each variant lets Rust convert automatically with `?`.
use thiserror::Error;

/// The canonical result alias used across all PhairDJ crates.
pub type Result<T> = std::result::Result<T, Error>;

/// All errors that can occur inside PhairDJ.
#[derive(Debug, Error)]
pub enum Error {
    /// A settings file could not be read or parsed.
    #[error("settings error: {0}")]
    Settings(String),

    /// A settings document violated the settings schema.
    ///
    /// The variant names the file, the key, the expected value and the value
    /// that was found, so the user can repair the file without guessing.
    #[error("schema violation in {file}: key '{key}' expects {expected}, but found {found}")]
    Schema {
        file: String,
        key: String,
        expected: String,
        found: String,
    },

    /// A required file was not found on disk.
    #[error("file not found: {path}")]
    FileNotFound { path: String },

    /// An I/O operation failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// A TOML deserialisation error.
    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    /// A JSON error (used for macro/schema files).
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// A SQLite database error.  Added when phairdj-library is compiled in.
    #[error("database error: {0}")]
    Database(String),

    /// An error from an external library that we wrap as a string to avoid
    /// leaking the dependency into the public API.
    #[error("{0}")]
    Other(String),
}

impl Error {
    /// Convenience constructor for `Error::Other`.
    pub fn other(msg: impl Into<String>) -> Self {
        Error::Other(msg.into())
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_error_is_prefixed() {
        let err = Error::Settings("bad value".into());
        assert_eq!(err.to_string(), "settings error: bad value");
    }

    #[test]
    fn file_not_found_error_contains_the_path() {
        let err = Error::FileNotFound {
            path: "/music/missing.flac".into(),
        };
        assert_eq!(err.to_string(), "file not found: /music/missing.flac");
    }

    #[test]
    fn io_error_converts_via_from() {
        let io = std::io::Error::new(std::io::ErrorKind::NotFound, "no such file");
        let err: Error = io.into();
        assert!(matches!(err, Error::Io(_)));
        assert!(err.to_string().starts_with("I/O error:"));
        assert!(err.to_string().contains("no such file"));
    }

    #[test]
    fn toml_error_converts_via_from() {
        let source = toml::from_str::<toml::Value>("not = = toml").expect_err("invalid toml");
        let err: Error = source.into();
        assert!(matches!(err, Error::Toml(_)));
        assert!(err.to_string().starts_with("TOML parse error:"));
    }

    #[test]
    fn json_error_converts_via_from() {
        let source = serde_json::from_str::<serde_json::Value>("{").expect_err("invalid json");
        let err: Error = source.into();
        assert!(matches!(err, Error::Json(_)));
        assert!(err.to_string().starts_with("JSON error:"));
    }

    #[test]
    fn other_error_carries_the_message_verbatim() {
        assert_eq!(Error::other("boom").to_string(), "boom");
    }

    #[test]
    fn database_error_is_distinct_from_other() {
        let err = Error::Database("db down".into());
        assert!(matches!(err, Error::Database(_)));
        assert!(!matches!(err, Error::Other(_)));
        assert_eq!(err.to_string(), "database error: db down");
    }

    #[test]
    fn the_result_alias_carries_the_project_error_type() {
        fn fallible(flag: bool) -> Result<u8> {
            if flag {
                Ok(1)
            } else {
                Err(Error::other("nope"))
            }
        }
        assert!(fallible(true).is_ok());
        let err = fallible(false).expect_err("must fail");
        assert_eq!(err.to_string(), "nope");
    }
}
