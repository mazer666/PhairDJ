// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! PERF-006 — the search latency benchmark.
//!
//! The benchmark fills a library with N tracks, runs M searches over it and
//! reports the measured percentiles. It prints the query plan SQLite uses
//! (criterion 3) and fails when the p99 is beyond the budget of the
//! requirement, so a regression fails the pipeline (criterion 4).
//!
//! Usage: `search_latency [tracks] [queries]` — the defaults are the
//! values of the requirement: 10 000 tracks and 1 000 queries.

use std::time::Instant;

use phairdj_library::{Library, Query, Track};

/// Budget of PERF-006 for a library of 10 000 tracks.
const BUDGET_10K_MS: f64 = 50.0;

/// Budget of PERF-006 for a library of 100 000 tracks.
const BUDGET_100K_MS: f64 = 200.0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tracks: usize = std::env::args()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(10_000);
    let queries: usize = std::env::args()
        .nth(2)
        .and_then(|value| value.parse().ok())
        .unwrap_or(1_000);
    let budget = if tracks <= 10_000 {
        BUDGET_10K_MS
    } else {
        BUDGET_100K_MS
    };

    let directory = tempfile::tempdir()?;
    let library = Library::open(directory.path().join("library.db"))?;

    let rows: Vec<Track> = (0..tracks).map(track_for).collect();
    library.insert_tracks(&rows)?;
    println!(
        "library filled with {} tracks ({} rows in the database)",
        tracks,
        library.count()?
    );

    // The plan the search uses — PERF-006 criterion 3.
    let plan = library.explain_query_plan(
        "SELECT id FROM tracks WHERE LOWER(title) LIKE '%track 1%' ESCAPE '\\' OR LOWER(artist) LIKE '%track 1%' ESCAPE '\\'",
    )?;
    println!("query plan:");
    for step in &plan {
        println!("  {step}");
    }

    // Warm-up: the first query would otherwise contain the first parse.
    for _ in 0..10 {
        library.search(&Query::text("track"))?;
    }

    let mut samples: Vec<f64> = Vec::with_capacity(queries);
    let mut hits = 0usize;
    for index in 0..queries {
        let query = Query::text(format!("track {}", index % tracks));
        let start = Instant::now();
        let result = library.search(&query)?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        hits += result.len();
    }

    samples.sort_by(|left, right| left.partial_cmp(right).expect("no NaN in a duration"));
    let p50 = percentile(&samples, 0.50);
    let p95 = percentile(&samples, 0.95);
    let p99 = percentile(&samples, 0.99);
    let maximum = samples.last().copied().unwrap_or_default();

    println!("tracks: {tracks}, queries: {queries}, rows found: {hits}");
    println!(
        "p50 {p50:.3} ms | p95 {p95:.3} ms | p99 {p99:.3} ms | max {maximum:.3} ms | budget {budget:.0} ms"
    );

    if p99 > budget {
        eprintln!(
            "the p99 search latency of {p99:.3} ms is beyond the budget of {budget:.0} ms (PERF-006)"
        );
        std::process::exit(1);
    }

    Ok(())
}

/// A track with the fields the search filters on.
fn track_for(index: usize) -> Track {
    let mut track = Track::new_from_path(format!("/music/track-{index}.wav"));
    track.title = Some(format!("Track {index}"));
    track.artist = Some(format!("Artist {}", index % 500));
    track.album = Some(format!("Album {}", index % 50));
    track.bpm = Some(120.0 + (index % 80) as f32);
    track.duration_ms = Some(180_000 + (index % 120_000) as u64);
    track
}

/// The value at the given percentile of the sorted samples.
fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() as f64 - 1.0) * fraction).round() as usize;
    sorted[index.min(sorted.len() - 1)]
}
