// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The measurement of the search latency at the reference size of the
//! library (LIB-005 AC4, PERF-006).
//!
//! The test fills a temporary library with 10 000 tracks, runs **1 000**
//! search queries — the sample count PERF-006, criterion 1 names — and 200
//! evaluations of a smart crate over it, and reports the *measured* median
//! and 99th percentile in milliseconds.  The numbers are printed, so that
//! the run itself carries the evidence; nothing here is a placeholder.
//!
//! The budget the test enforces is the one of PERF-006, criterion 1: 50 ms
//! at the 99th percentile for 10 000 tracks.  The median is asserted
//! against the same budget, so that a regression that only shows in the
//! typical query cannot pass unnoticed.
//!
//! PERF-006, criterion 2 (100 000 tracks, ≤ 200 ms) is **not** measured
//! here; it belongs to the large-library benchmark of LIB-008 and stays
//! *pending* until it exists.

use std::time::Instant;

use phairdj_library::{Library, Query, SmartCrateFilter, Track};

/// The number of tracks of the reference dataset.
const TRACK_COUNT: usize = 10_000;

/// The number of search queries — PERF-006, criterion 1.
const QUERY_COUNT: usize = 1_000;

/// The number of evaluations of a smart crate over the same library.
const CRATE_COUNT: usize = 200;

/// The budget PERF-006, criterion 1 sets for 10 000 tracks, in milliseconds.
const BUDGET_MS: f64 = 50.0;

#[test]
fn the_search_of_a_library_with_ten_thousand_tracks_stays_fast() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let library = Library::open(directory.path().join("library.db")).expect("the library opens");

    let rows: Vec<Track> = (0..TRACK_COUNT).map(track_for).collect();
    library.insert_tracks(&rows).expect("the library is filled");
    assert_eq!(
        library.count().expect("the number of tracks"),
        TRACK_COUNT as i64
    );

    // The query plan the search uses — PERF-006, criterion 3. The statement
    // is prepared once and cached by the library, so the plan is the one of
    // the cached statement.
    let plan = library
        .explain_query_plan(
            "SELECT id FROM tracks WHERE LOWER(title) LIKE '%track 1%' ESCAPE '\\' \
             OR LOWER(artist) LIKE '%track 1%' ESCAPE '\\'",
        )
        .expect("the query plan is readable");
    println!("query plan:");
    for step in &plan {
        println!("  {step}");
    }

    // The warm-up: the first query would otherwise carry the first parse
    // of the statement and the first read of the pages.
    for index in 0..5 {
        let _ = library.search(&Query::text(format!("Track {index}")));
        let _ = library.evaluate_smart_crate_filter(&filter_for(index));
    }

    let mut search_samples: Vec<f64> = Vec::with_capacity(QUERY_COUNT);
    let mut crate_samples: Vec<f64> = Vec::with_capacity(CRATE_COUNT);
    let mut hits = 0usize;

    for index in 0..QUERY_COUNT {
        let query = Query::text(format!("Track {}", index * 7 % TRACK_COUNT));
        let start = Instant::now();
        let found = library.search(&query).expect("the search answers");
        search_samples.push(elapsed_ms(start));
        hits += found.len();
    }

    for index in 0..CRATE_COUNT {
        let filter = filter_for(index);
        let start = Instant::now();
        let members = library
            .evaluate_smart_crate_filter(&filter)
            .expect("the crate answers");
        crate_samples.push(elapsed_ms(start));
        assert!(
            !members.is_empty(),
            "the crate must hold tracks (index {index}, filter {filter:?})"
        );
    }

    let search_median = percentile(&mut search_samples, 0.50);
    let search_p99 = percentile(&mut search_samples, 0.99);
    let crate_median = percentile(&mut crate_samples, 0.50);
    let crate_p99 = percentile(&mut crate_samples, 0.99);

    println!(
        "library: {TRACK_COUNT} tracks, {QUERY_COUNT} search queries, {CRATE_COUNT} smart-crate evaluations, {hits} rows found"
    );
    println!(
        "search:        median {search_median:.3} ms | p99 {search_p99:.3} ms | budget {BUDGET_MS:.0} ms"
    );
    println!(
        "smart crate:   median {crate_median:.3} ms | p99 {crate_p99:.3} ms | budget {BUDGET_MS:.0} ms"
    );

    assert!(
        search_median <= BUDGET_MS,
        "the median of the search is {search_median:.3} ms and is beyond the budget of {BUDGET_MS:.0} ms"
    );
    assert!(
        search_p99 <= BUDGET_MS,
        "the p99 of the search is {search_p99:.3} ms and is beyond the budget of {BUDGET_MS:.0} ms"
    );
    assert!(
        crate_median <= BUDGET_MS,
        "the median of the smart crate is {crate_median:.3} ms and is beyond the budget of {BUDGET_MS:.0} ms"
    );
    assert!(
        crate_p99 <= BUDGET_MS,
        "the p99 of the smart crate is {crate_p99:.3} ms and is beyond the budget of {BUDGET_MS:.0} ms"
    );
}

/// A track with the fields the search filters on.
fn track_for(index: usize) -> Track {
    let mut track = Track::new_from_path(format!("/music/track-{index}.wav"));
    track.title = Some(format!("Track {index}"));
    track.artist = Some(format!("Artist {}", index % 500));
    track.album = Some(format!("Album {}", index % 50));
    track.bpm = Some(120.0 + (index % 80) as f32);
    track.key = Some("Am".to_string());
    track.duration_ms = Some(180_000 + (index % 120_000) as u64);
    track
}

/// The rules of the smart crate the test evaluates.
///
/// The rules ask for an artist and for a tempo range that every track of
/// that artist fits into, so that the crate always holds tracks and the
/// measurement is not polluted by empty results.
fn filter_for(index: usize) -> SmartCrateFilter {
    SmartCrateFilter {
        bpm_min: Some(120.0),
        bpm_max: Some(199.0),
        text_query: Some(format!("Artist {}", index % 500)),
        ..SmartCrateFilter::empty()
    }
}

/// The milliseconds that passed since `start`.
fn elapsed_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// The value at the given percentile of the samples.
///
/// The samples are sorted in place; the caller does not need them again.
fn percentile(samples: &mut [f64], fraction: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_by(|left, right| left.partial_cmp(right).expect("no NaN in a duration"));
    let index = ((samples.len() as f64 - 1.0) * fraction).round() as usize;
    samples[index.min(samples.len() - 1)]
}
