// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! model.rs — the pure part of the desktop shell.
//!
//! Everything in this module is a plain function over plain data: no
//! window, no widget, no I/O.  That keeps the behaviour of the shell
//! testable without a display server and keeps the panels thin: they
//! render what the model produces.

use phairdj_core::config::loudness_label;
use phairdj_library::{AnalysisState, ScanReport, Track};

use crate::camelot;

mod loaded_track;

pub use loaded_track::loaded_track;

/// The column the track list is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    /// Sort by title.
    Title,
    /// Sort by artist.
    Artist,
    /// Sort by album.
    Album,
    /// Sort by duration.
    Duration,
    /// Sort by BPM.
    Bpm,
    /// Sort by key, in the order of the Camelot wheel.
    Key,
    /// Sort by the measured loudness.
    Loudness,
}

impl SortKey {
    /// The label of the sort button in the user interface.
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Title => "Title",
            SortKey::Artist => "Artist",
            SortKey::Album => "Album",
            SortKey::Duration => "Duration",
            SortKey::Bpm => "BPM",
            SortKey::Key => "Key",
            SortKey::Loudness => "Loudness",
        }
    }
}

/// The file name of a path, without the directories.
fn file_name(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rsplit_once('/') {
        Some((_, name)) if !name.is_empty() => name.to_string(),
        _ => {
            if trimmed.is_empty() {
                "(unknown file)".to_string()
            } else {
                trimmed.to_string()
            }
        }
    }
}

/// The title of a track, falling back to the file name.
///
/// A file that was imported without readable tags has no title; the list
/// shows the file name in that case instead of an empty cell.
pub fn track_title(track: &Track) -> String {
    match track.title.as_deref().map(str::trim) {
        Some(title) if !title.is_empty() => title.to_string(),
        _ => file_name(&track.path),
    }
}

/// The artist of a track, or an empty string when it is unknown.
pub fn track_artist(track: &Track) -> String {
    track.artist.clone().unwrap_or_default()
}

/// The album of a track, or an empty string when it is unknown.
pub fn track_album(track: &Track) -> String {
    track.album.clone().unwrap_or_default()
}

/// Filter the tracks by a free text fragment.
///
/// The fragment is matched case-insensitively against the title, the
/// artist and the album.  An empty fragment matches every track.
pub fn filter_tracks(tracks: &[Track], query: &str) -> Vec<Track> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return tracks.to_vec();
    }

    tracks
        .iter()
        .filter(|track| {
            let title = track_title(track).to_lowercase();
            let artist = track_artist(track).to_lowercase();
            let album = track_album(track).to_lowercase();
            title.contains(&needle) || artist.contains(&needle) || album.contains(&needle)
        })
        .cloned()
        .collect()
}

/// The tracks whose key fits harmonically to one of the reference keys.
///
/// The reference keys are the keys that are on the decks.  A track
/// without a key fits to nothing: the library must never claim a match
/// it has not understood.
pub fn filter_tracks_harmonically(tracks: &[Track], references: &[&str]) -> Vec<Track> {
    tracks
        .iter()
        .filter(|track| track_fits_harmonically(track, references))
        .cloned()
        .collect()
}

/// The tracks whose tempo lies inside the given bounds.
///
/// The bounds are inclusive.  A track whose tempo was never measured
/// does not belong to a bounded list: the library must never claim a
/// tempo it has not measured.
pub fn filter_tracks_by_tempo(tracks: &[Track], min: Option<f32>, max: Option<f32>) -> Vec<Track> {
    if min.is_none() && max.is_none() {
        return tracks.to_vec();
    }

    tracks
        .iter()
        .filter(|track| match track.bpm {
            Some(bpm) => {
                min.map(|bound| bpm >= bound).unwrap_or(true)
                    && max.map(|bound| bpm <= bound).unwrap_or(true)
            }
            None => false,
        })
        .cloned()
        .collect()
}

/// True when the key of the track fits to one of the reference keys.
pub fn track_fits_harmonically(track: &Track, references: &[&str]) -> bool {
    let Some(key) = track.key.as_deref() else {
        return false;
    };

    camelot::is_compatible_with_any(key, references)
}

/// Sort the tracks by the given key.
///
/// Rows without a value for the key are pushed to the end, so a missing
/// title never hides a track that has one.
pub fn sort_tracks(tracks: &mut [Track], key: SortKey) {
    match key {
        SortKey::Title => tracks.sort_by(|a, b| {
            compare_text(&track_title(a), &track_title(b))
                .then_with(|| compare_text(&track_artist(a), &track_artist(b)))
        }),
        SortKey::Artist => tracks.sort_by(|a, b| {
            compare_text(&track_artist(a), &track_artist(b))
                .then_with(|| compare_text(&track_title(a), &track_title(b)))
        }),
        SortKey::Album => tracks.sort_by(|a, b| {
            compare_text(&track_album(a), &track_album(b))
                .then_with(|| compare_text(&track_title(a), &track_title(b)))
        }),
        SortKey::Duration => tracks.sort_by(|a, b| {
            a.duration_ms
                .unwrap_or(u64::MAX)
                .cmp(&b.duration_ms.unwrap_or(u64::MAX))
                .then_with(|| compare_text(&track_title(a), &track_title(b)))
        }),
        SortKey::Bpm => tracks.sort_by(|a, b| {
            a.bpm
                .unwrap_or(f32::MAX)
                .partial_cmp(&b.bpm.unwrap_or(f32::MAX))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| compare_text(&track_title(a), &track_title(b)))
        }),
        SortKey::Key => tracks.sort_by(|a, b| {
            compare_key(a, b).then_with(|| compare_text(&track_title(a), &track_title(b)))
        }),
        SortKey::Loudness => tracks.sort_by(|a, b| {
            a.loudness_lufs
                .unwrap_or(f32::MAX)
                .partial_cmp(&b.loudness_lufs.unwrap_or(f32::MAX))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| compare_text(&track_title(a), &track_title(b)))
        }),
    }
}

/// Compare two tracks by the key, in the order of the Camelot wheel.
///
/// A track without a key comes last: a key the library does not know
/// cannot be placed on the wheel.
fn compare_key(a: &Track, b: &Track) -> std::cmp::Ordering {
    let position = |track: &Track| {
        track
            .key
            .as_deref()
            .and_then(camelot::parse)
            .map(|key| key.wheel_position())
    };

    match (position(a), position(b)) {
        (Some(first), Some(second)) => first.cmp(&second),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

/// Compare two strings case-insensitively, empty values last.
fn compare_text(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.trim().is_empty(), b.trim().is_empty()) {
        (true, true) => std::cmp::Ordering::Equal,
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        (false, false) => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

/// Format a duration as `mm:ss`, or `h:mm:ss` when it is longer than an hour.
///
/// An unknown duration is shown as an em dash.
pub fn format_duration(duration_ms: Option<u64>) -> String {
    match duration_ms {
        Some(ms) => {
            let total_seconds = ms / 1000;
            let seconds = total_seconds % 60;
            let minutes = (total_seconds / 60) % 60;
            let hours = total_seconds / 3600;
            if hours > 0 {
                format!("{hours}:{minutes:02}:{seconds:02}")
            } else {
                format!("{minutes}:{seconds:02}")
            }
        }
        None => "—".to_string(),
    }
}

/// Format the BPM of a track.
pub fn format_bpm(bpm: Option<f32>) -> String {
    match bpm {
        Some(value) => format!("{value:.1}"),
        None => "—".to_string(),
    }
}

/// The measured loudness of a track, as the list shows it.
///
/// A track that was never measured reads `—`: the list never shows a
/// level that was not measured.
pub fn format_loudness(loudness_lufs: Option<f32>) -> String {
    loudness_label(loudness_lufs)
}

/// The label of an analysis state in the user interface.
pub fn analysis_state_label(state: AnalysisState) -> &'static str {
    match state {
        AnalysisState::Pending => "pending",
        AnalysisState::Analysing => "analysing",
        AnalysisState::Done => "done",
        AnalysisState::Failed => "failed",
    }
}

/// One line describing the result of a folder scan.
///
/// The numbers come from the scan report, never from a guess.
pub fn scan_summary(report: &ScanReport) -> String {
    format!(
        "Scanned {} file(s): {} imported, {} skipped, {} duplicate(s), {} failed.",
        report.scanned_files,
        report.imported,
        report.skipped,
        report.duplicates,
        report.failed.len()
    )
}

/// The failures of a scan, one line per failed file.
pub fn scan_failure_lines(report: &ScanReport) -> Vec<String> {
    report
        .failed
        .iter()
        .map(|(path, reason)| format!("{}: {reason}", path.display()))
        .collect()
}

/// The text shown when the library holds no track at all.
pub fn empty_library_notice() -> &'static str {
    "No tracks yet — scan your music folder"
}

/// The text shown when a filter hides every track.
pub fn empty_filter_notice() -> &'static str {
    "No track matches the current filter."
}

/// The current time in unix milliseconds.
pub fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|delta| delta.as_millis() as i64)
        .unwrap_or(0)
}

/// Format a unix timestamp in milliseconds as `YYYY-MM-DD HH:MM:SS` UTC.
///
/// The conversion is done by hand so the shell needs no date library.
pub fn format_timestamp(unix_ms: i64) -> String {
    let total_seconds = unix_ms.div_euclid(1000);
    let days = total_seconds.div_euclid(86_400);
    let seconds_of_day = total_seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3600;
    let minute = (seconds_of_day % 3600) / 60;
    let second = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

/// Convert a day number since the epoch into a civil date.
///
/// This is the well known algorithm of Howard Hinnant for the proleptic
/// Gregorian calendar.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use phairdj_core::TrackId;
    use phairdj_library::StemsState;

    /// A track with the given title, artist and album.
    fn track(title: &str, artist: &str, album: &str) -> Track {
        Track {
            id: TrackId::new(),
            path: format!("/music/{title}.flac"),
            rel_path: Some(format!("{title}.flac")),
            title: Some(title.to_string()),
            artist: Some(artist.to_string()),
            album: Some(album.to_string()),
            duration_ms: Some(210_000),
            bpm: Some(128.0),
            key: None,
            imported_at: 0,
            analyzed_at: None,
            analysis_state: AnalysisState::Pending,
            stems_state: StemsState::Pending,
            content_hash: None,
            file_size_bytes: None,
            file_mtime_ms: None,
            loudness_lufs: None,
            peak_dbfs: None,
            true_peak_dbfs: None,
            notes: None,
        }
    }

    /// A track without any tags at all.
    fn untitled(path: &str) -> Track {
        let mut value = track("", "", "");
        value.path = path.to_string();
        value.title = None;
        value.artist = None;
        value.album = None;
        value
    }

    #[test]
    fn an_empty_filter_keeps_every_track() {
        let tracks = vec![track("Alpha", "A", "One"), track("Beta", "B", "Two")];
        assert_eq!(filter_tracks(&tracks, "").len(), 2);
        assert_eq!(filter_tracks(&tracks, "   ").len(), 2);
    }

    #[test]
    fn a_filter_matches_an_exact_title() {
        let tracks = vec![track("Alpha", "A", "One"), track("Beta", "B", "Two")];
        let filtered = filter_tracks(&tracks, "Alpha");
        assert_eq!(filtered.len(), 1);
        assert_eq!(track_title(&filtered[0]), "Alpha");
    }

    #[test]
    fn a_filter_matches_a_substring() {
        let tracks = vec![track("Alpha Wave", "A", "One"), track("Beta", "B", "Two")];
        let filtered = filter_tracks(&tracks, "pha W");
        assert_eq!(filtered.len(), 1);
        assert_eq!(track_title(&filtered[0]), "Alpha Wave");
    }

    #[test]
    fn a_filter_ignores_the_case() {
        let tracks = vec![track("Alpha Wave", "A", "One")];
        assert_eq!(filter_tracks(&tracks, "ALPHA").len(), 1);
        assert_eq!(filter_tracks(&tracks, "alpha").len(), 1);
    }

    #[test]
    fn a_filter_matches_the_artist() {
        let tracks = vec![track("Alpha", "Miles Davis", "One")];
        assert_eq!(filter_tracks(&tracks, "miles").len(), 1);
        assert_eq!(filter_tracks(&tracks, "coltrane").len(), 0);
    }

    #[test]
    fn a_filter_matches_the_album() {
        let tracks = vec![track("Alpha", "A", "Kind of Blue")];
        assert_eq!(filter_tracks(&tracks, "kind of").len(), 1);
    }

    #[test]
    fn a_filter_matches_the_file_name_of_an_untitled_track() {
        let tracks = vec![untitled("/music/unheard/field-recording.wav")];
        assert_eq!(filter_tracks(&tracks, "field-recording").len(), 1);
        assert_eq!(track_title(&tracks[0]), "field-recording.wav");
    }

    #[test]
    fn sorting_by_title_orders_case_insensitively() {
        let mut tracks = vec![track("beta", "B", "Two"), track("Alpha", "A", "One")];
        sort_tracks(&mut tracks, SortKey::Title);
        assert_eq!(track_title(&tracks[0]), "Alpha");
        assert_eq!(track_title(&tracks[1]), "beta");
    }

    #[test]
    fn sorting_by_artist_orders_the_list() {
        let mut tracks = vec![track("Alpha", "Zeta", "One"), track("Beta", "Alpha", "Two")];
        sort_tracks(&mut tracks, SortKey::Artist);
        assert_eq!(track_artist(&tracks[0]), "Alpha");
    }

    #[test]
    fn sorting_pushes_rows_without_a_value_to_the_end() {
        let mut tracks = vec![untitled("/music/b.wav"), track("Alpha", "A", "One")];
        sort_tracks(&mut tracks, SortKey::Artist);
        assert_eq!(track_artist(&tracks[0]), "A");
        assert!(tracks[1].artist.is_none());
    }

    #[test]
    fn sorting_by_duration_uses_the_length_of_the_track() {
        let mut short = track("Short", "A", "One");
        short.duration_ms = Some(60_000);
        let mut long = track("Long", "A", "One");
        long.duration_ms = Some(300_000);
        let mut tracks = vec![long, short];
        sort_tracks(&mut tracks, SortKey::Duration);
        assert_eq!(track_title(&tracks[0]), "Short");
    }

    #[test]
    fn a_duration_is_formatted_as_minutes_and_seconds() {
        assert_eq!(format_duration(Some(0)), "0:00");
        assert_eq!(format_duration(Some(5_000)), "0:05");
        assert_eq!(format_duration(Some(65_000)), "1:05");
        assert_eq!(format_duration(Some(210_000)), "3:30");
    }

    #[test]
    fn a_long_duration_keeps_the_hours() {
        assert_eq!(format_duration(Some(3_661_000)), "1:01:01");
    }

    #[test]
    fn an_unknown_duration_is_shown_as_a_dash() {
        assert_eq!(format_duration(None), "—");
    }

    #[test]
    fn the_bpm_is_formatted_with_one_decimal() {
        assert_eq!(format_bpm(Some(128.0)), "128.0");
        assert_eq!(format_bpm(Some(128.26)), "128.3");
        assert_eq!(format_bpm(None), "—");
    }

    #[test]
    fn a_scan_summary_reports_the_real_numbers() {
        let report = ScanReport {
            scanned_files: 12,
            imported: 7,
            skipped: 3,
            duplicates: 1,
            failed: vec![(
                std::path::PathBuf::from("/music/broken.flac"),
                "unsupported format".to_string(),
            )],
        };
        let summary = scan_summary(&report);
        assert!(summary.contains("12 file(s)"), "{summary}");
        assert!(summary.contains("7 imported"), "{summary}");
        assert!(summary.contains("3 skipped"), "{summary}");
        assert!(summary.contains("1 duplicate"), "{summary}");
        assert!(summary.contains("1 failed"), "{summary}");
    }

    #[test]
    fn a_scan_failure_names_the_path_and_the_reason() {
        let report = ScanReport {
            failed: vec![(
                std::path::PathBuf::from("/music/broken.flac"),
                "unsupported format".to_string(),
            )],
            ..ScanReport::default()
        };
        let lines = scan_failure_lines(&report);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("/music/broken.flac"), "{lines:?}");
        assert!(lines[0].contains("unsupported format"), "{lines:?}");
    }

    #[test]
    fn the_analysis_state_is_named() {
        assert_eq!(analysis_state_label(AnalysisState::Pending), "pending");
        assert_eq!(analysis_state_label(AnalysisState::Analysing), "analysing");
        assert_eq!(analysis_state_label(AnalysisState::Done), "done");
        assert_eq!(analysis_state_label(AnalysisState::Failed), "failed");
    }

    #[test]
    fn a_timestamp_is_formatted_as_utc() {
        assert_eq!(format_timestamp(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(
            format_timestamp(1_700_000_000_000),
            "2023-11-14 22:13:20 UTC"
        );
    }

    #[test]
    fn the_empty_notices_name_the_next_step() {
        assert!(empty_library_notice().contains("scan your music folder"));
        assert!(empty_filter_notice().contains("filter"));
    }

    #[test]
    fn a_track_fits_to_a_reference_key() {
        let mut fitting = track("Alpha", "A", "One");
        fitting.key = Some("Am".to_string());

        assert!(track_fits_harmonically(&fitting, &["Am"]));
        assert!(track_fits_harmonically(&fitting, &["Em", "Am"]));
        assert!(!track_fits_harmonically(&fitting, &["Db"]));
        assert!(!track_fits_harmonically(&fitting, &[]));
    }

    #[test]
    fn a_track_without_a_key_fits_to_nothing() {
        let without_key = track("Alpha", "A", "One");

        assert!(!track_fits_harmonically(&without_key, &["Am"]));
        assert!(!track_fits_harmonically(&without_key, &[]));
    }

    #[test]
    fn the_harmonic_filter_keeps_the_tracks_that_fit() {
        let mut fitting = track("Alpha", "A", "One");
        fitting.key = Some("Am".to_string());
        let mut other = track("Beta", "B", "Two");
        other.key = Some("Db".to_string());

        let filtered = filter_tracks_harmonically(&[fitting, other], &["Am"]);

        assert_eq!(filtered.len(), 1);
        assert_eq!(track_title(&filtered[0]), "Alpha");
    }
}
