// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! store.rs — the portable store of the macros.
//!
//! Requirements: MACRO-002 (macro storage format), MACRO-008 (fidelity
//! and portability), SEC-004 (least privilege for local data).
//!
//! Every macro is one plain JSON document in one directory of the
//! application-support area.  The user can read the document, change it
//! in a text editor and import it again — the format is the interface,
//! not an export format.
//!
//! The rules the store keeps:
//!
//!   * the directory is created with mode 0700, every document with mode
//!     0600, and the document is created with that mode instead of being
//!     widened afterwards (SEC-004 criterion 2),
//!   * a symbolic link in the place of a macro file is refused and its
//!     target is not written through (SEC-004 criterion 3),
//!   * a document that declares a schema version this build does not know
//!     is refused with a named error (MACRO-002 criterion 2).

use std::path::{Path, PathBuf};

use phairdj_core::config::diagnostics::refuse_symbolic_link;

use crate::config::SCHEMA_VERSION;
use crate::document::{parse_macro, render_macro};
use crate::{Macro, MacroError, Result};

/// The extension of a macro document.
const MACRO_EXTENSION: &str = "json";

/// The longest identifier a macro may carry.
///
/// The identifier becomes a file name, so its length is bounded.
const MAX_ID_LENGTH: usize = 128;

/// A directory of macro documents.
#[derive(Debug, Clone)]
pub struct MacroStore {
    /// The directory the documents live in.
    root: PathBuf,
}

/// A short description of a macro in the store.
///
/// The summary is what a list view shows: it does not read the events of
/// the document.
#[derive(Debug, Clone, PartialEq)]
pub struct MacroSummary {
    /// The identifier of the macro.
    pub id: String,
    /// The name the user gave the macro.
    pub name: String,
    /// The length of the macro in bars.
    pub duration_bars: f32,
    /// The number of recorded events.
    pub event_count: usize,
}

impl MacroStore {
    /// Open a store in a directory.
    ///
    /// The directory is created when it does not exist and is made private
    /// to the user.  A directory that is a symbolic link is refused.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        phairdj_core::config::ensure_private_dir(&root)?;
        Ok(Self { root })
    }

    /// The directory the documents live in.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The directory of the macros in the application-support area.
    ///
    /// The path comes from the platform conventions (PLATFORM-007); it is
    /// never guessed.
    pub fn default_root() -> Result<PathBuf> {
        let diagnostics = phairdj_core::config::diagnostics()?;
        Ok(diagnostics.user_data_dir.join("macros"))
    }

    /// Open the store in the application-support area.
    pub fn in_app_support() -> Result<Self> {
        Self::new(Self::default_root()?)
    }

    /// Write a macro into the store.
    ///
    /// The document is written to a temporary file in the same directory
    /// and renamed into place, so a reader never sees a half-written
    /// document.  The file is created with mode 0600 (SEC-004).
    pub fn save(&self, macro_: &Macro) -> Result<PathBuf> {
        let file_name = file_name_for(&macro_.id)?;
        if macro_.name.trim().is_empty() {
            return Err(MacroError::EmptyName);
        }
        let path = self.root.join(&file_name);

        let mut document = macro_.clone();
        document.schema_version = SCHEMA_VERSION;
        document.recompute_duration();

        let text = render_macro(&document)?;
        write_private_file(&path, &text)?;
        Ok(path)
    }

    /// Read a macro from the store.
    pub fn load(&self, id: &str) -> Result<Macro> {
        let file_name = file_name_for(id)?;
        let path = self.root.join(&file_name);
        if !path.exists() {
            return Err(MacroError::NotFound {
                id: id.to_string(),
                root: self.root.display().to_string(),
            });
        }
        let text = read_private_file(&path)?;
        parse_macro(&text)
    }

    /// The macros in the store, ordered by identifier.
    ///
    /// A document that cannot be read is reported instead of being
    /// skipped: the user has to know that a file of the store is broken.
    pub fn list(&self) -> Result<Vec<MacroSummary>> {
        let mut summaries = Vec::new();
        let entries = std::fs::read_dir(&self.root)?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if path.extension().and_then(|value| value.to_str()) != Some(MACRO_EXTENSION) {
                continue;
            }
            let text = read_private_file(&path)?;
            let macro_ = parse_macro(&text)?;
            summaries.push(MacroSummary {
                id: macro_.id.clone(),
                name: macro_.name.clone(),
                duration_bars: macro_.duration_bars(),
                event_count: macro_.event_count(),
            });
        }
        summaries.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(summaries)
    }

    /// Remove a macro from the store.
    pub fn delete(&self, id: &str) -> Result<()> {
        let file_name = file_name_for(id)?;
        let path = self.root.join(&file_name);
        if !path.exists() {
            return Err(MacroError::NotFound {
                id: id.to_string(),
                root: self.root.display().to_string(),
            });
        }
        std::fs::remove_file(&path)?;
        Ok(())
    }

    /// Import a macro document from a file outside the store.
    ///
    /// The document is read, checked and written into the store, so the
    /// imported macro is stored like every other one (MACRO-008 criterion 2).
    pub fn import_file(&self, path: &Path) -> Result<Macro> {
        let text = read_private_file(path)?;
        let macro_ = parse_macro(&text)?;
        self.save(&macro_)?;
        Ok(macro_)
    }

    /// Write a macro document to a file outside the store.
    ///
    /// The document is portable: it holds the events, the anchor and the
    /// track pair, and nothing that belongs to this installation.
    pub fn export_file(&self, macro_: &Macro, path: &Path) -> Result<PathBuf> {
        let mut document = macro_.clone();
        document.schema_version = SCHEMA_VERSION;
        document.recompute_duration();
        let text = render_macro(&document)?;
        write_private_file(path, &text)?;
        Ok(path.to_path_buf())
    }
}

/// The file name a macro identifier stands for.
fn file_name_for(id: &str) -> Result<String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_ID_LENGTH {
        return Err(MacroError::InvalidMacroId { id: id.to_string() });
    }
    if trimmed == "." || trimmed == ".." {
        return Err(MacroError::InvalidMacroId { id: id.to_string() });
    }
    let usable = trimmed
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character));
    if !usable {
        return Err(MacroError::InvalidMacroId { id: id.to_string() });
    }
    Ok(format!("{trimmed}.{MACRO_EXTENSION}"))
}

/// Refuse a path that is a symbolic link.
///
/// The refusal is the one of the core, so that the rule is the same for
/// the settings file, the database and the macros (SEC-004 criterion 3).
fn refuse_link(path: &Path) -> Result<()> {
    refuse_symbolic_link(path).map_err(|_| MacroError::SymlinkRefused {
        path: path.display().to_string(),
    })
}

/// Read a file that holds user data.
fn read_private_file(path: &Path) -> Result<String> {
    refuse_link(path)?;
    Ok(std::fs::read_to_string(path)?)
}

/// Write a file that holds user data.
///
/// The file is created with mode 0600 in the first place — it is never
/// widened and narrowed again, so it is never readable by another
/// account in between (SEC-004 criterion 2).  The document is written to
/// a temporary file in the same directory and renamed into place, so that
/// a reader never sees a half-written document.
fn write_private_file(path: &Path, contents: &str) -> Result<()> {
    refuse_link(path)?;

    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "macro".to_string());
    let temporary = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));

    let result = write_new_private_file(&temporary, contents).and_then(|()| {
        refuse_link(path)?;
        std::fs::rename(&temporary, path)?;
        Ok(())
    });

    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

/// Create a file with the permissions of user data and write into it.
fn write_new_private_file(path: &Path, contents: &str) -> Result<()> {
    use std::io::Write;

    refuse_link(path)?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(phairdj_core::config::diagnostics::file_mode());
    }
    let mut file = options.open(path)?;
    file.write_all(contents.as_bytes())?;
    file.flush()?;
    drop(file);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            path,
            std::fs::Permissions::from_mode(phairdj_core::config::diagnostics::file_mode()),
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use phairdj_core::types::Deck;
    use phairdj_core::TrackId;

    use super::*;
    use crate::{MacroAnchor, MacroEvent};

    fn new_store() -> (tempfile::TempDir, MacroStore) {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let store = MacroStore::new(directory.path().join("macros")).expect("the store opens");
        (directory, store)
    }

    fn macro_with_id(id: &str) -> Macro {
        Macro::new(
            id,
            "Beat Drop",
            [TrackId::new(), TrackId::new()],
            MacroAnchor::bar(Deck::A, 8.0),
            vec![MacroEvent::new(0.0, "deck.A.fader", 1.0)],
        )
    }

    #[test]
    fn a_store_creates_its_directory() {
        let (_directory, store) = new_store();
        assert!(store.root().is_dir());
    }

    #[test]
    fn the_directory_is_private_to_the_user() {
        let (_directory, store) = new_store();
        let permissions = phairdj_core::config::describe_permissions(store.root());
        assert_eq!(permissions, "0700", "the directory must be private");
    }

    #[test]
    fn a_saved_macro_is_read_back() {
        let (_directory, store) = new_store();
        let macro_ = macro_with_id("macro-1");
        store.save(&macro_).expect("the macro is saved");
        let back = store.load("macro-1").expect("the macro is read");
        assert_eq!(back.id, macro_.id);
        assert_eq!(back.name, macro_.name);
        assert_eq!(back.events, macro_.events);
        assert_eq!(back.tracks, macro_.tracks);
    }

    #[test]
    fn the_document_is_a_json_file_with_the_name_of_the_macro() {
        let (_directory, store) = new_store();
        let path = store.save(&macro_with_id("macro-1")).expect("saved");
        assert_eq!(path.file_name().unwrap(), "macro-1.json");
        let text = std::fs::read_to_string(&path).expect("the document is read");
        let value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["id"], "macro-1");
    }

    #[test]
    fn the_document_is_private_to_the_user() {
        let (_directory, store) = new_store();
        let path = store.save(&macro_with_id("macro-1")).expect("saved");
        let permissions = phairdj_core::config::describe_permissions(&path);
        assert_eq!(permissions, "0600", "the document must be private");
    }

    #[test]
    fn a_missing_macro_is_reported_with_its_name() {
        let (_directory, store) = new_store();
        let error = store.load("macro-1").expect_err("the macro is missing");
        match error {
            MacroError::NotFound { id, .. } => assert_eq!(id, "macro-1"),
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn an_identifier_that_cannot_be_a_file_name_is_refused() {
        let (_directory, store) = new_store();
        let error = store
            .save(&macro_with_id("../escape"))
            .expect_err("no file name");
        assert!(matches!(error, MacroError::InvalidMacroId { .. }));
        let error = store.load("a/b").expect_err("no file name");
        assert!(matches!(error, MacroError::InvalidMacroId { .. }));
    }

    #[test]
    fn the_store_lists_its_macros_in_a_stable_order() {
        let (_directory, store) = new_store();
        store.save(&macro_with_id("macro-b")).expect("saved");
        store.save(&macro_with_id("macro-a")).expect("saved");
        let summaries = store.list().expect("the store is listed");
        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[0].id, "macro-a");
        assert_eq!(summaries[1].id, "macro-b");
        assert_eq!(summaries[0].name, "Beat Drop");
        assert_eq!(summaries[0].event_count, 1);
    }

    #[test]
    fn an_empty_store_lists_nothing() {
        let (_directory, store) = new_store();
        assert!(store.list().expect("the store is listed").is_empty());
    }

    #[test]
    fn a_macro_without_a_name_is_refused() {
        let (_directory, store) = new_store();
        let mut macro_ = macro_with_id("macro-1");
        macro_.name = "   ".to_string();
        let error = store.save(&macro_).expect_err("no name");
        assert!(matches!(error, MacroError::EmptyName));
    }

    #[test]
    fn a_macro_can_be_deleted() {
        let (_directory, store) = new_store();
        store.save(&macro_with_id("macro-1")).expect("saved");
        store.delete("macro-1").expect("the macro is deleted");
        assert!(store.load("macro-1").is_err());
        assert!(store.list().expect("listed").is_empty());
    }

    #[test]
    fn deleting_a_missing_macro_is_reported() {
        let (_directory, store) = new_store();
        let error = store.delete("macro-1").expect_err("the macro is missing");
        assert!(matches!(error, MacroError::NotFound { .. }));
    }

    #[test]
    #[cfg(unix)]
    fn a_symbolic_link_in_the_place_of_a_document_is_refused() {
        let (_directory, store) = new_store();
        let target = store.root().join("target.json");
        std::fs::write(&target, "{}").expect("the target is written");
        let link = store.root().join("macro-1.json");
        std::os::unix::fs::symlink(&target, &link).expect("the link is created");

        let error = store
            .save(&macro_with_id("macro-1"))
            .expect_err("the link is refused");
        assert!(matches!(error, MacroError::SymlinkRefused { .. }));
        assert_eq!(
            std::fs::read_to_string(&target).expect("the target is read"),
            "{}",
            "the target must not be written through"
        );
    }

    #[test]
    #[cfg(unix)]
    fn a_symbolic_link_in_the_place_of_a_document_is_not_read() {
        let (_directory, store) = new_store();
        let target = store.root().join("target.json");
        std::fs::write(&target, "{}").expect("the target is written");
        let link = store.root().join("macro-1.json");
        std::os::unix::fs::symlink(&target, &link).expect("the link is created");

        let error = store.load("macro-1").expect_err("the link is refused");
        assert!(matches!(error, MacroError::SymlinkRefused { .. }));
    }

    #[test]
    fn a_macro_survives_the_store_round_trip() {
        let (_directory, store) = new_store();
        let macro_ = macro_with_id("macro-1");
        store.save(&macro_).expect("saved");
        let back = store.load("macro-1").expect("read");
        assert_eq!(back, macro_);
    }

    #[test]
    fn a_macro_can_be_exported_and_imported_into_another_store() {
        let (_first, store) = new_store();
        let macro_ = macro_with_id("macro-1");
        store.save(&macro_).expect("saved");

        let export_directory = tempfile::tempdir().expect("a temporary directory");
        let export_path = export_directory.path().join("macro-1.json");
        store
            .export_file(&macro_, &export_path)
            .expect("the macro is exported");

        let (_second, other) = new_store();
        let imported = other
            .import_file(&export_path)
            .expect("the macro is imported");
        assert_eq!(imported.events, macro_.events);
        assert_eq!(imported.tracks, macro_.tracks);
        assert_eq!(other.load("macro-1").expect("read").events, macro_.events);
    }

    #[test]
    fn an_exported_document_is_private_to_the_user() {
        let (_directory, store) = new_store();
        let export_directory = tempfile::tempdir().expect("a temporary directory");
        let export_path = export_directory.path().join("macro-1.json");
        store
            .export_file(&macro_with_id("macro-1"), &export_path)
            .expect("the macro is exported");
        let permissions = phairdj_core::config::describe_permissions(&export_path);
        assert_eq!(permissions, "0600");
    }

    #[test]
    fn a_document_with_a_future_version_is_refused_by_the_store() {
        let (_directory, store) = new_store();
        let path = store.root().join("macro-9.json");
        std::fs::write(&path, "{\"schema_version\": 99}").expect("the document is written");
        let error = store.load("macro-9").expect_err("the version is refused");
        assert!(matches!(
            error,
            MacroError::UnsupportedVersion {
                found: 99,
                supported: 1
            }
        ));
    }

    #[test]
    fn a_broken_document_in_the_store_is_reported() {
        let (_directory, store) = new_store();
        let path = store.root().join("macro-9.json");
        std::fs::write(&path, "{").expect("the document is written");
        let error = store.list().expect_err("the broken document is reported");
        assert!(matches!(error, MacroError::Json(_)));
    }
}
