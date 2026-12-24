// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! search.rs — Library search.
//!
//! The query is evaluated in the database.  Text matching is
//! case-insensitive and covers title, artist and album; a query may
//! narrow the result further with an explicit artist or title and with a
//! BPM range.  The result order is stable, so the list does not jump
//! around while the user types.
//!
//! The case folding follows the rules of SQLite's `LOWER()`, which
//! covers ASCII.  A title that only differs in a non-ASCII letter is
//! therefore not found by a differently cased query.

use phairdj_core::Result;
use serde::{Deserialize, Serialize};

use crate::connect::Library;
use crate::schema::Track;

/// Default number of rows a search returns.
pub const DEFAULT_LIMIT: u32 = 200;

/// A search query.
///
/// Every field is optional; an empty query returns the whole library.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Query {
    /// Free-text fragment matched against title / artist / album.
    #[serde(default)]
    pub text: Option<String>,
    /// Fragment that must be contained in the title.
    #[serde(default)]
    pub title: Option<String>,
    /// Fragment that must be contained in the artist.
    #[serde(default)]
    pub artist: Option<String>,
    /// Inclusive minimum BPM.
    #[serde(default)]
    pub bpm_min: Option<f32>,
    /// Inclusive maximum BPM.
    #[serde(default)]
    pub bpm_max: Option<f32>,
    /// Maximum number of rows returned (default 200).
    #[serde(default)]
    pub limit: Option<u32>,
    /// Hint for the caller: the matched fragment may be highlighted in the
    /// result row.  The library does not draw anything itself.
    #[serde(default)]
    pub highlight: Option<bool>,
}

impl Query {
    /// A query that only carries a text fragment.
    pub fn text(query: impl Into<String>) -> Self {
        Self {
            text: Some(query.into()),
            ..Default::default()
        }
    }
}

/// Run a search.
pub fn search(lib: &Library, q: &Query) -> Result<Vec<Track>> {
    let mut sql = format!(
        "SELECT {} FROM tracks WHERE 1=1",
        crate::schema::TRACK_COLUMNS
    );
    let mut args: Vec<rusqlite::types::Value> = Vec::new();

    if let Some(text) = non_empty(&q.text) {
        sql.push_str(" AND (LOWER(title) LIKE ? ESCAPE '\\'");
        sql.push_str(" OR LOWER(artist) LIKE ? ESCAPE '\\'");
        sql.push_str(" OR LOWER(album) LIKE ? ESCAPE '\\')");
        let pattern = like_pattern(&text);
        args.push(pattern.clone().into());
        args.push(pattern.clone().into());
        args.push(pattern.into());
    }
    if let Some(title) = non_empty(&q.title) {
        sql.push_str(" AND LOWER(title) LIKE ? ESCAPE '\\'");
        args.push(like_pattern(&title).into());
    }
    if let Some(artist) = non_empty(&q.artist) {
        sql.push_str(" AND LOWER(artist) LIKE ? ESCAPE '\\'");
        args.push(like_pattern(&artist).into());
    }
    if let Some(min) = q.bpm_min {
        sql.push_str(" AND bpm >= ?");
        args.push((min as f64).into());
    }
    if let Some(max) = q.bpm_max {
        sql.push_str(" AND bpm <= ?");
        args.push((max as f64).into());
    }
    // A stable order: the same query always returns the same rows in the
    // same order, independent of the storage layout.
    sql.push_str(" ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE,");
    sql.push_str(" title COLLATE NOCASE, id");
    sql.push_str(" LIMIT ?");
    args.push((q.limit.unwrap_or(DEFAULT_LIMIT) as i64).into());

    // PERF-006 criterion 3: the statement is prepared once and cached, so
    // a repeated query does not re-parse the SQL text.
    let mut stmt = lib
        .conn()
        .prepare_cached(&sql)
        .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;

    let rows = stmt
        .query_map(rusqlite::params_from_iter(args.iter()), Track::from_row)
        .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| phairdj_core::Error::Database(e.to_string()))?);
    }
    Ok(out)
}

impl Library {
    /// Run a search against this library.
    pub fn search(&self, q: &Query) -> Result<Vec<Track>> {
        search(self, q)
    }
}

/// Treat an empty string like "no filter".
fn non_empty(value: &Option<String>) -> Option<String> {
    value
        .as_ref()
        .map(|text| text.trim().to_lowercase())
        .filter(|text| !text.is_empty())
}

/// Build a LIKE pattern in which the wildcards of the needle are literal.
pub(crate) fn like_pattern(needle: &str) -> String {
    let mut escaped = String::with_capacity(needle.len() + 2);
    escaped.push('%');
    for character in needle.chars() {
        if matches!(character, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped.push('%');
    escaped
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::Library;
    use crate::schema::Track;

    fn lib_with_three_tracks() -> (tempfile::TempDir, Library) {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path().join("lib.db")).unwrap();
        let mk = |title: &str, artist: &str, bpm: f32| {
            let mut t = Track::new_from_path(format!("/music/{title}.flac"));
            t.title = Some(title.into());
            t.artist = Some(artist.into());
            t.bpm = Some(bpm);
            lib.insert_track(&t).unwrap();
        };
        mk("Strobe", "Deadmau5", 128.0);
        mk("Levels", "Avicii", 126.0);
        mk("Ghosts", "Deadmau5", 105.0);
        (dir, lib)
    }

    #[test]
    fn an_empty_query_returns_everything() {
        let (_dir, lib) = lib_with_three_tracks();
        assert_eq!(search(&lib, &Query::default()).unwrap().len(), 3);
    }

    #[test]
    fn a_text_query_filters_by_artist() {
        let (_dir, lib) = lib_with_three_tracks();
        let res = search(&lib, &Query::text("Deadmau5")).unwrap();
        assert_eq!(res.len(), 2);
    }

    #[test]
    fn a_text_query_filters_by_title() {
        let (_dir, lib) = lib_with_three_tracks();
        let res = search(&lib, &Query::text("Levels")).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].title.as_deref(), Some("Levels"));
    }

    #[test]
    fn a_text_query_ignores_the_case() {
        let (_dir, lib) = lib_with_three_tracks();
        assert_eq!(search(&lib, &Query::text("deadmau5")).unwrap().len(), 2);
        assert_eq!(search(&lib, &Query::text("DEADMAU5")).unwrap().len(), 2);
        assert_eq!(search(&lib, &Query::text("sTrObE")).unwrap().len(), 1);
    }

    #[test]
    fn an_artist_filter_matches_case_insensitively() {
        let (_dir, lib) = lib_with_three_tracks();
        let q = Query {
            artist: Some("avicii".into()),
            ..Default::default()
        };
        let res = search(&lib, &q).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].title.as_deref(), Some("Levels"));
    }

    #[test]
    fn a_title_filter_matches_case_insensitively() {
        let (_dir, lib) = lib_with_three_tracks();
        let q = Query {
            title: Some("ghosts".into()),
            ..Default::default()
        };
        let res = search(&lib, &q).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].artist.as_deref(), Some("Deadmau5"));
    }

    #[test]
    fn a_bpm_range_filters() {
        let (_dir, lib) = lib_with_three_tracks();
        let q = Query {
            bpm_min: Some(120.0),
            bpm_max: Some(127.0),
            ..Default::default()
        };
        let res = search(&lib, &q).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].title.as_deref(), Some("Levels"));
    }

    #[test]
    fn the_limit_caps_the_number_of_rows() {
        let (_dir, lib) = lib_with_three_tracks();
        let q = Query {
            limit: Some(2),
            ..Default::default()
        };
        assert_eq!(search(&lib, &q).unwrap().len(), 2);
    }

    #[test]
    fn the_order_of_the_results_is_stable() {
        let (_dir, lib) = lib_with_three_tracks();
        let first = search(&lib, &Query::default()).unwrap();
        let second = search(&lib, &Query::default()).unwrap();
        let paths: Vec<&str> = first.iter().map(|track| track.path.as_str()).collect();
        let again: Vec<&str> = second.iter().map(|track| track.path.as_str()).collect();
        assert_eq!(paths, again);
        // Sorted by artist: Avicii first, then the two Deadmau5 tracks.
        assert_eq!(paths[0], "/music/Levels.flac");
        assert_eq!(paths[1], "/music/Ghosts.flac");
        assert_eq!(paths[2], "/music/Strobe.flac");
    }

    #[test]
    fn an_album_is_searchable() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path().join("lib.db")).unwrap();
        let mut track = Track::new_from_path("/music/song.flac");
        track.title = Some("Song".into());
        track.artist = Some("Artist".into());
        track.album = Some("Albumname".into());
        lib.insert_track(&track).unwrap();

        let res = search(&lib, &Query::text("Albumname")).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].album.as_deref(), Some("Albumname"));
    }

    #[test]
    fn a_lower_bpm_bound_alone_filters() {
        let (_dir, lib) = lib_with_three_tracks();
        let q = Query {
            bpm_min: Some(120.0),
            ..Default::default()
        };
        let res = search(&lib, &q).unwrap();
        assert_eq!(res.len(), 2);
        assert!(res.iter().all(|track| track.bpm.unwrap() >= 120.0));
    }

    #[test]
    fn combined_filters_narrow_the_result() {
        let (_dir, lib) = lib_with_three_tracks();
        let q = Query {
            text: Some("Deadmau5".into()),
            bpm_max: Some(120.0),
            ..Default::default()
        };
        let res = search(&lib, &q).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].title.as_deref(), Some("Ghosts"));
    }

    #[test]
    fn a_percent_sign_in_the_query_is_escaped_and_matches_nothing() {
        let (_dir, lib) = lib_with_three_tracks();
        assert!(search(&lib, &Query::text("%")).unwrap().is_empty());
    }

    #[test]
    fn an_underscore_in_the_query_is_escaped() {
        let (_dir, lib) = lib_with_three_tracks();
        assert!(search(&lib, &Query::text("_")).unwrap().is_empty());
    }

    #[test]
    fn tracks_without_a_bpm_are_excluded_by_a_bpm_filter() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path().join("lib.db")).unwrap();
        lib.insert_track(&Track::new_from_path("/music/no-bpm.flac"))
            .unwrap();
        let q = Query {
            bpm_min: Some(100.0),
            ..Default::default()
        };
        assert!(search(&lib, &q).unwrap().is_empty());
    }

    #[test]
    fn the_highlight_hint_is_carried_by_the_query() {
        let q = Query {
            highlight: Some(true),
            ..Query::text("deadmau5")
        };
        assert_eq!(q.highlight, Some(true));
    }
}
