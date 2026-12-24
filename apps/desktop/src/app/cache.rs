// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/cache.rs — the numbers of the cache of the library and its clear.
//!
//! The panel of the settings shows what the cache of the user costs and
//! offers the actions that belong to it: the analysis of the tracks
//! that are still missing their numbers, the clear of the waveform
//! cache and the clear of the stem cache.
//!
//! The rules that hold here:
//!   - the numbers come from the real library, never from a placeholder;
//!   - the clear of the waveform cache asks twice, because the waveform
//!     of a track is the result of a long decoding and the user should
//!     not throw it away by accident;
//!   - the clear of the stem cache asks twice as well, because the
//!     stems are the result of a long separation;
//!   - a clear touches the waveforms or the stems and nothing else: the
//!     tracks, the crates, the phrases, the beatgrids, the measurements
//!     and the separation model of the user stay where they are.

use iced::Task;

use super::io;
use super::{AppState, Message};

/// Read the numbers of the cache again.
///
/// The reading is cheap: it counts the rows of the tables and adds up
/// the length of the stored waveforms.
pub fn refresh_stats(state: &mut AppState) -> Task<Message> {
    if let Some(error) = read_stats(state) {
        state.cache_notice = Some(error);
    }
    Task::none()
}

/// Read the numbers of the cache and the size of the stem cache.
///
/// The answer is the message of a failed reading; a successful reading
/// leaves the message of the last action alone, so the report of a clear
/// survives the reading that follows it.
fn read_stats(state: &mut AppState) -> Option<String> {
    match io::load_cache_stats(&state.library_path) {
        Ok(stats) => {
            state.cache_stats = Some(stats);
            state.stems_cache_bytes = io::stems_cache_size(&state.cache_root);
            None
        }
        Err(error) => Some(format!("The cache could not be read: {error}")),
    }
}

/// Ask the user whether the waveform cache may be cleared.
///
/// The panel shows the warning and the second button; nothing is deleted
/// before the user answers.
pub fn request_clear(state: &mut AppState) -> Task<Message> {
    state.cache_clear_confirmed = true;
    Task::none()
}

/// Keep the waveform cache.
pub fn cancel_clear(state: &mut AppState) -> Task<Message> {
    state.cache_clear_confirmed = false;
    Task::none()
}

/// Clear the waveform cache and read the numbers again.
///
/// Only the waveforms are deleted; the numbers of the panel are read
/// again afterwards, so the user sees the empty cache.
pub fn clear_waveform_cache(state: &mut AppState) -> Task<Message> {
    state.cache_clear_confirmed = false;

    let report = match io::clear_waveform_cache(&state.library_path) {
        Ok(removed) => format!("The waveform cache was cleared ({removed} waveform(s) removed)."),
        Err(error) => format!("The waveform cache was not cleared: {error}"),
    };

    // The reading comes first: the report of the clear is the message the
    // user waits for, so it is written last.
    let failure = read_stats(state);
    state.cache_notice = Some(match failure {
        Some(error) => format!("{report} {error}"),
        None => report,
    });

    Task::none()
}

/// Ask the user whether the stem cache may be cleared.
///
/// The panel shows the warning and the second button; nothing is deleted
/// before the user answers.
pub fn request_clear_stems(state: &mut AppState) -> Task<Message> {
    state.stems_cache_clear_confirmed = true;
    Task::none()
}

/// Keep the stem cache.
pub fn cancel_clear_stems(state: &mut AppState) -> Task<Message> {
    state.stems_cache_clear_confirmed = false;
    Task::none()
}

/// Clear the stem cache and read the numbers again.
///
/// Only the derived stem files are deleted; the tracks of the user, the
/// library and the separation model stay where they are.  The numbers of
/// the panel are read again afterwards, so the user sees the empty cache.
pub fn clear_stems_cache(state: &mut AppState) -> Task<Message> {
    state.stems_cache_clear_confirmed = false;

    let report = match io::clear_stems_cache(&state.cache_root) {
        Ok(freed) => format!(
            "The stem cache was cleared ({} freed).",
            format_bytes(freed)
        ),
        Err(error) => format!("The stem cache was not cleared: {error}"),
    };

    // The reading comes first: the report of the clear is the message the
    // user waits for, so it is written last.
    let failure = read_stats(state);
    state.cache_notice = Some(match failure {
        Some(error) => format!("{report} {error}"),
        None => report,
    });

    Task::none()
}

/// A size in bytes as a readable string.
///
/// The unit is the one the user knows: bytes, kilobytes, megabytes or
/// gigabytes.  The number behind the unit is exact for the bytes and
/// rounded for the bigger units.
pub fn format_bytes(bytes: u64) -> String {
    const KIBIBYTE: u64 = 1024;
    const MEBIBYTE: u64 = 1024 * 1024;
    const GIBIBYTE: u64 = 1024 * 1024 * 1024;

    if bytes < KIBIBYTE {
        return format!("{bytes} B");
    }
    if bytes < MEBIBYTE {
        return format!("{:.1} KB", bytes as f64 / KIBIBYTE as f64);
    }
    if bytes < GIBIBYTE {
        return format!("{:.1} MB", bytes as f64 / MEBIBYTE as f64);
    }
    format!("{:.2} GB", bytes as f64 / GIBIBYTE as f64)
}
