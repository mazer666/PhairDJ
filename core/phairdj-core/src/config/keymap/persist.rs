// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! config/keymap/persist.rs — the file of the keyboard map.
//!
//! The map is read from a TOML document and written back into one.  The
//! file of the user is written with the permissions of a private file
//! and in one step, so that a half written map can never be read
//! (SEC-004, criterion 3).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::{Error, Result};

use super::binding::Binding;
use super::key_spec::KeySpec;
use super::{Intent, Keymap};

/// The shipped keymap, embedded at compile time.
///
/// The file is the source of truth of the shipped bindings; the copy on
/// the disk is read as well, so that a user can change the map without
/// rebuilding the application.
pub const EMBEDDED_KEYMAP: &str = include_str!("../../../../../config/keymap.toml");

/// The name of the file the key map of the user is written to.
///
/// The file lives next to the settings of the user, in the
/// configuration directory of the platform.
pub const USER_KEYMAP_FILE_NAME: &str = "keymap.toml";

/// The file the keymap is written in.
#[derive(Debug, Deserialize)]
struct KeymapFile {
    /// The bindings of the file.
    #[serde(default)]
    keymap: BTreeMap<String, String>,
    /// The keys the file releases.
    #[serde(default)]
    released: Vec<String>,
}

impl Keymap {
    /// Read a keymap from a TOML document.
    ///
    /// A binding with an intent this build does not know is an error:
    /// the map is refused instead of carrying a binding that does
    /// nothing.
    pub fn parse(text: &str) -> Result<Keymap> {
        let file: KeymapFile = toml::from_str(text)?;
        let mut bindings = Vec::new();

        for (key_text, intent_text) in &file.keymap {
            let key = KeySpec::parse(key_text)?;
            let intent = Intent::parse(intent_text).ok_or_else(|| {
                Error::Settings(format!(
                    "the key '{key_text}' names the unknown intent '{intent_text}'"
                ))
            })?;
            bindings.push(Binding {
                key,
                intent,
                intent_text: intent_text.clone(),
            });
        }

        Ok(Keymap {
            bindings,
            released: file.released,
        })
    }

    /// The keymap that is shipped with the application.
    pub fn embedded() -> Result<Keymap> {
        Keymap::parse(EMBEDDED_KEYMAP)
    }

    /// The map as the file of the user writes it.
    ///
    /// The document holds the bindings of the map and the keys the map
    /// releases; reading it back gives the same map.
    pub fn to_toml(&self) -> String {
        let mut text = String::from(
            "# PhairDJ — the keyboard map of the user.\n\
             #\n\
             # The bindings of this file win over the shipped ones, key by\n\
             # key.  A key in the list `released` has lost its shipped\n\
             # binding.\n\
             #\n\
             # The file belongs to the user: PhairDJ writes it when a key is\n\
             # rebound and reads it when the application starts.\n",
        );

        if !self.released.is_empty() {
            text.push_str("\nreleased = [");
            for (number, released) in self.released.iter().enumerate() {
                if number > 0 {
                    text.push_str(", ");
                }
                text.push_str(&format!("\"{}\"", escape(released)));
            }
            text.push_str("]\n");
        }

        text.push_str("\n[keymap]\n");

        let mut sorted: Vec<&Binding> = self.bindings.iter().collect();
        sorted.sort_by_key(|binding| binding.key.as_string());

        for binding in sorted {
            text.push_str(&format!(
                "\"{}\" = \"{}\"\n",
                escape(&binding.key.as_string()),
                escape(&binding.intent_text)
            ));
        }

        text
    }

    /// Write the map into a file.
    ///
    /// The file is written as a whole and replaces the old one in one
    /// step, with the permissions of a private file: a half written map
    /// can never be read (SEC-004, criterion 3).
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            crate::config::diagnostics::ensure_private_dir(parent)?;
        }

        // A symbolic link in the place of the map would change a file
        // the application does not own.
        crate::config::diagnostics::refuse_symbolic_link(path)?;

        let text = self.to_toml();
        let temporary = path.with_extension("toml.tmp");
        crate::config::write_private_file(&temporary, &text)?;
        std::fs::rename(&temporary, path)?;

        Ok(())
    }
}

/// Escape a text for a TOML string.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}
