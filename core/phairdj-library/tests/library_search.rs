// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! Integration tests for the library search (AC-M1-03).

mod common;

use common::wav_file;
use phairdj_library::{scan_folder, Library, Query, ScanOptions};

/// A library with three scanned tracks in two artist folders.
fn scanned_library() -> (tempfile::TempDir, Library) {
    let (dir, library) = common::library();
    let music = dir.path().join("music");
    let mut tone = 0;
    for (artist, tracks) in [
        ("Deadmau5", vec!["Strobe", "Ghosts"]),
        ("Avicii", vec!["Levels"]),
    ] {
        let folder = music.join(artist);
        std::fs::create_dir_all(&folder).expect("create folder");
        for title in tracks.iter() {
            // Every track gets its own tone, so every track has its own
            // content hash.
            let frequency = 220.0 + tone as f32 * 55.0;
            tone += 1;
            wav_file(&folder, &format!("{title}.wav"), frequency);
        }
    }
    scan_folder(&library, &music, &ScanOptions::default()).expect("scan");
    (dir, library)
}

#[test]
fn a_scanned_library_is_searchable_by_artist() {
    let (_dir, library) = scanned_library();
    let query = Query {
        text: Some("Deadmau5".into()),
        ..Default::default()
    };
    let result = library.search(&query).expect("search");
    assert_eq!(result.len(), 2);
}

#[test]
fn a_scanned_library_is_searchable_by_title() {
    let (_dir, library) = scanned_library();
    let query = Query {
        text: Some("Levels".into()),
        ..Default::default()
    };
    let result = library.search(&query).expect("search");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].artist.as_deref(), Some("Avicii"));
}

#[test]
fn the_search_ignores_the_case() {
    let (_dir, library) = scanned_library();
    for needle in ["deadmau5", "DEADMAU5", "DeAdMaU5"] {
        let query = Query {
            text: Some(needle.into()),
            ..Default::default()
        };
        assert_eq!(library.search(&query).expect("search").len(), 2);
    }
}

#[test]
fn the_search_ignores_the_case_of_the_title() {
    let (_dir, library) = scanned_library();
    let query = Query {
        title: Some("sTrObE".into()),
        ..Default::default()
    };
    let result = library.search(&query).expect("search");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].title.as_deref(), Some("Strobe"));
}

#[test]
fn the_artist_filter_finds_the_tracks_of_one_artist() {
    let (_dir, library) = scanned_library();
    let query = Query {
        artist: Some("avicii".into()),
        ..Default::default()
    };
    let result = library.search(&query).expect("search");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].title.as_deref(), Some("Levels"));
}

#[test]
fn a_query_without_a_match_returns_nothing() {
    let (_dir, library) = scanned_library();
    let query = Query {
        text: Some("there is no such track".into()),
        ..Default::default()
    };
    assert!(library.search(&query).expect("search").is_empty());
}

#[test]
fn the_search_respects_the_limit() {
    let (_dir, library) = scanned_library();
    let query = Query {
        limit: Some(2),
        ..Default::default()
    };
    assert_eq!(library.search(&query).expect("search").len(), 2);
}

#[test]
fn the_order_of_the_results_is_stable() {
    let (_dir, library) = scanned_library();
    let query = Query::default();
    let first: Vec<String> = library
        .search(&query)
        .expect("search")
        .into_iter()
        .map(|track| track.path)
        .collect();
    let second: Vec<String> = library
        .search(&query)
        .expect("search")
        .into_iter()
        .map(|track| track.path)
        .collect();
    assert_eq!(first, second);
    assert_eq!(first.len(), 3);
    // Avicii comes first, the two Deadmau5 tracks are sorted by title.
    assert!(first[0].ends_with("Levels.wav"));
    assert!(first[1].ends_with("Ghosts.wav"));
    assert!(first[2].ends_with("Strobe.wav"));
}

#[test]
fn the_search_returns_the_scanned_tracks_in_the_library() {
    let (_dir, library) = scanned_library();
    let query = Query {
        text: Some("avi".into()),
        ..Default::default()
    };
    // Only "Avicii" contains the fragment.
    let result = library.search(&query).expect("search");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].artist.as_deref(), Some("Avicii"));
}

#[test]
fn the_query_carries_the_highlight_hint() {
    let (_dir, library) = scanned_library();
    let query = Query {
        text: Some("strobe".into()),
        highlight: Some(true),
        ..Default::default()
    };
    assert_eq!(query.highlight, Some(true));
    assert_eq!(library.search(&query).expect("search").len(), 1);
}

#[test]
fn the_search_finds_the_tracks_of_a_scanned_folder_by_a_part_of_the_path() {
    let (dir, library) = scanned_library();
    let query = Query {
        text: Some("deadmau5".into()),
        limit: Some(1),
        ..Default::default()
    };
    let result = library.search(&query).expect("search");
    assert_eq!(result.len(), 1);
    assert!(result[0]
        .path
        .starts_with(dir.path().to_str().expect("path")));
}
