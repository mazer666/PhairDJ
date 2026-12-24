// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! smart_crates.rs — the smart crates of the library.
//!
//! A smart crate is a saved query: it stores the rules that describe a
//! set of tracks (tempo range, key, free text, loudness range) and the
//! library evaluates those rules whenever the crate is opened.
//!
//! The rules live in two places, and they must agree:
//!
//!   * the pure predicate [`SmartCrateFilter::matches`], which the
//!     interface uses to filter the tracks it already holds;
//!   * the SQL statement of the database, which the library runs (see
//!     the `smart_crates_store` module).
//!
//! A track that was never measured cannot answer a rule about its
//! tempo or its loudness: such a track never belongs to a crate that
//! asks for one of them.

use serde::{Deserialize, Serialize};

use crate::camelot;
use crate::schema::Track;

// ---------------------------------------------------------------------------
// The rules of a crate
// ---------------------------------------------------------------------------

/// The rules that describe the tracks of a smart crate.
///
/// Every rule is optional; a crate without any rule holds every track
/// of the library.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SmartCrateFilter {
    /// Inclusive lower bound of the tempo.
    #[serde(default)]
    pub bpm_min: Option<f32>,
    /// Inclusive upper bound of the tempo.
    #[serde(default)]
    pub bpm_max: Option<f32>,
    /// The key the tracks must have, in either spelling.
    ///
    /// The text is matched against the name of the key ("Am") and
    /// against the code of the Camelot wheel ("8A").
    #[serde(default)]
    pub key_query: Option<String>,
    /// Free text that must appear in the title, the artist or the album.
    #[serde(default)]
    pub text_query: Option<String>,
    /// Inclusive lower bound of the measured loudness, in LUFS.
    #[serde(default)]
    pub loudness_min_lufs: Option<f32>,
    /// Inclusive upper bound of the measured loudness, in LUFS.
    #[serde(default)]
    pub loudness_max_lufs: Option<f32>,
}

impl SmartCrateFilter {
    /// A crate without any rule.
    pub fn empty() -> Self {
        Self::default()
    }

    /// A crate that asks for a tempo range.
    pub fn bpm_range(min: f32, max: f32) -> Self {
        Self {
            bpm_min: Some(min),
            bpm_max: Some(max),
            ..Self::default()
        }
    }

    /// True when the filter holds no rule at all.
    pub fn is_empty(&self) -> bool {
        self.bpm_min.is_none()
            && self.bpm_max.is_none()
            && self
                .key_query
                .as_ref()
                .map(|text| text.trim().is_empty())
                .unwrap_or(true)
            && self
                .text_query
                .as_ref()
                .map(|text| text.trim().is_empty())
                .unwrap_or(true)
            && self.loudness_min_lufs.is_none()
            && self.loudness_max_lufs.is_none()
    }

    /// True when the track belongs to the crate.
    ///
    /// The rule about the key is answered by the Camelot wheel: a crate
    /// that asks for "8A" holds every track that was filed as "Am" and
    /// every track that was filed as "8A".
    pub fn matches(&self, track: &Track) -> bool {
        self.matches_tempo(track)
            && self.matches_key(track)
            && self.matches_text(track)
            && self.matches_loudness(track)
    }

    /// The rule about the tempo.
    fn matches_tempo(&self, track: &Track) -> bool {
        if let Some(min) = self.bpm_min {
            match track.bpm {
                Some(bpm) if bpm >= min => {}
                _ => return false,
            }
        }
        if let Some(max) = self.bpm_max {
            match track.bpm {
                Some(bpm) if bpm <= max => {}
                _ => return false,
            }
        }
        true
    }

    /// The rule about the key.
    ///
    /// The rule is public inside the crate, because the database needs
    /// it: the wheel cannot be expressed in SQL.
    pub(crate) fn matches_key(&self, track: &Track) -> bool {
        let Some(query) = self.key_query.as_deref().map(str::trim) else {
            return true;
        };
        if query.is_empty() {
            return true;
        }
        let Some(key) = track.key.as_deref() else {
            return false;
        };

        if key.trim().eq_ignore_ascii_case(query) {
            return true;
        }

        match (camelot::parse(key), camelot::parse(query)) {
            (Some(found), Some(wanted)) => found.format().eq_ignore_ascii_case(&wanted.format()),
            _ => false,
        }
    }

    /// The rule about the free text.
    fn matches_text(&self, track: &Track) -> bool {
        let Some(query) = self.text_query.as_deref().map(str::trim) else {
            return true;
        };
        if query.is_empty() {
            return true;
        }

        let needle = query.to_lowercase();
        let fields = [
            track.title.as_deref(),
            track.artist.as_deref(),
            track.album.as_deref(),
        ];

        fields
            .into_iter()
            .flatten()
            .any(|field| field.to_lowercase().contains(&needle))
    }

    /// The rule about the measured loudness.
    fn matches_loudness(&self, track: &Track) -> bool {
        if let Some(min) = self.loudness_min_lufs {
            match track.loudness_lufs {
                Some(value) if value >= min => {}
                _ => return false,
            }
        }
        if let Some(max) = self.loudness_max_lufs {
            match track.loudness_lufs {
                Some(value) if value <= max => {}
                _ => return false,
            }
        }
        true
    }

    /// A short description of the rules, for the interface.
    ///
    /// The description names the rules that are set; a crate without
    /// rules says so.
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = Vec::new();

        match (self.bpm_min, self.bpm_max) {
            (Some(min), Some(max)) => parts.push(format!("{min:.0}-{max:.0} BPM")),
            (Some(min), None) => parts.push(format!("{min:.0}+ BPM")),
            (None, Some(max)) => parts.push(format!("up to {max:.0} BPM")),
            (None, None) => {}
        }

        if let Some(key) = self.key_query.as_deref().map(str::trim) {
            if !key.is_empty() {
                parts.push(format!("key {key}"));
            }
        }

        if let Some(text) = self.text_query.as_deref().map(str::trim) {
            if !text.is_empty() {
                parts.push(format!("“{text}”"));
            }
        }

        match (self.loudness_min_lufs, self.loudness_max_lufs) {
            (Some(min), Some(max)) => parts.push(format!("{min:.0} to {max:.0} LUFS")),
            (Some(min), None) => parts.push(format!("{min:.0}+ LUFS")),
            (None, Some(max)) => parts.push(format!("up to {max:.0} LUFS")),
            (None, None) => {}
        }

        if parts.is_empty() {
            return "every track".to_string();
        }
        parts.join(", ")
    }
}

// ---------------------------------------------------------------------------
// The crate
// ---------------------------------------------------------------------------

/// A smart crate of the library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmartCrate {
    /// The number of the crate in the database.
    pub id: i64,
    /// The name the user gave to the crate.
    pub name: String,
    /// The rules of the crate.
    pub filter: SmartCrateFilter,
    /// True for the crates that ship with the application.
    ///
    /// The shipped crates are a starting point, not a part of the
    /// library of the user: the interface offers no delete button for
    /// them, but the user may still change them.
    pub is_default: bool,
    /// When the crate was written, in unix milliseconds.
    pub created_at: i64,
}

impl SmartCrate {
    /// The name of the crate.
    pub fn label(&self) -> &str {
        self.name.as_str()
    }

    /// The rules of the crate.
    pub fn filter(&self) -> &SmartCrateFilter {
        &self.filter
    }

    /// True when the track belongs to the crate.
    pub fn matches(&self, track: &Track) -> bool {
        self.filter.matches(track)
    }
}
