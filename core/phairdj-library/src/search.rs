// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! search.rs — Library search.
//!
//! Phase 1: simple LIKE-based search on title and artist.
//! Phase 2 will switch to FTS5 for full-text search.

use phairdj_core::Result;
use serde::{Deserialize, Serialize};

use crate::connect::Library;
use crate::schema::Track;

/// A search query.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Query {
    /// Free-text fragment matched against title / artist / album.
    pub text: Option<String>,
    /// Inclusive minimum BPM.
    pub bpm_min: Option<f32>,
    /// Inclusive maximum BPM.
    pub bpm_max: Option<f32>,
    /// Maximum number of rows returned (default 200).
    pub limit: Option<u32>,
}

/// Run a search.
pub fn search(lib: &Library, q: &Query) -> Result<Vec<Track>> {
    let mut sql = String::from(
        "SELECT id, path, rel_path, title, artist, album,
                duration_ms, bpm, key,
                imported_at, analyzed_at,
                analysis_state, stems_state
           FROM tracks WHERE 1=1",
    );
    let mut args: Vec<rusqlite::types::Value> = Vec::new();

    if let Some(text) = &q.text {
        let like = format!("%{}%", text.replace('%', "\\%"));
        sql.push_str(" AND (title LIKE ? OR artist LIKE ? OR album LIKE ?)");
        args.push(like.clone().into());
        args.push(like.clone().into());
        args.push(like.into());
    }
    if let Some(min) = q.bpm_min {
        sql.push_str(" AND bpm >= ?");
        args.push((min as f64).into());
    }
    if let Some(max) = q.bpm_max {
        sql.push_str(" AND bpm <= ?");
        args.push((max as f64).into());
    }
    sql.push_str(" ORDER BY artist, album, title");
    sql.push_str(" LIMIT ?");
    args.push((q.limit.unwrap_or(200) as i64).into());

    let mut stmt = lib
        .conn()
        .prepare(&sql)
        .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;

    // Convert Vec<Value> into a slice of &dyn ToSql via params_from_iter.
    let rows = stmt
        .query_map(rusqlite::params_from_iter(args.iter()), Track::from_row)
        .map_err(|e| phairdj_core::Error::Database(e.to_string()))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| phairdj_core::Error::Database(e.to_string()))?);
    }
    Ok(out)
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
    fn empty_query_returns_all() {
        let (_d, lib) = lib_with_three_tracks();
        let res = search(&lib, &Query::default()).unwrap();
        assert_eq!(res.len(), 3);
    }

    #[test]
    fn text_query_filters_by_artist() {
        let (_d, lib) = lib_with_three_tracks();
        let q = Query {
            text: Some("Deadmau5".into()),
            ..Default::default()
        };
        let res = search(&lib, &q).unwrap();
        assert_eq!(res.len(), 2);
    }

    #[test]
    fn bpm_range_filters() {
        let (_d, lib) = lib_with_three_tracks();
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
        let (_d, lib) = lib_with_three_tracks();
        let q = Query {
            limit: Some(2),
            ..Default::default()
        };
        assert_eq!(search(&lib, &q).unwrap().len(), 2);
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

        let q = Query {
            text: Some("Albumname".into()),
            ..Default::default()
        };
        let res = search(&lib, &q).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].album.as_deref(), Some("Albumname"));
    }

    #[test]
    fn a_lower_bpm_bound_alone_filters() {
        let (_d, lib) = lib_with_three_tracks();
        let q = Query {
            bpm_min: Some(120.0),
            ..Default::default()
        };
        let res = search(&lib, &q).unwrap();
        assert_eq!(res.len(), 2);
        assert!(res.iter().all(|t| t.bpm.unwrap() >= 120.0));
    }

    #[test]
    fn combined_filters_narrow_the_result() {
        let (_d, lib) = lib_with_three_tracks();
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
        let (_d, lib) = lib_with_three_tracks();
        // The wildcard is escaped, so the query must not behave like "%".
        let q = Query {
            text: Some("%".into()),
            ..Default::default()
        };
        assert!(search(&lib, &q).unwrap().is_empty());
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
}
