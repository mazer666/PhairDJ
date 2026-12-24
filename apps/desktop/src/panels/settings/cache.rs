// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/settings/cache.rs — the cache of the library and the analysis.
//!
//! The section shows what the cache of the user holds: the waveforms
//! with their exact size, the phrases, the beatgrids and the stem cache
//! on the disk.  It offers the actions that belong to the cache: the
//! analysis of the tracks that still miss their numbers, the clear of
//! the waveform cache and the clear of the stem cache.
//!
//! The clear of the waveform cache asks twice.  The waveform of a track
//! is the result of a long decoding, and the user should not throw it
//! away by accident; the second button names what is going to happen.
//! Only the waveforms are deleted — the tracks, the crates, the phrases,
//! the beatgrids and the measurements of the user stay.
//!
//! The clear of the stem cache asks twice as well.  Only the separated
//! stems are deleted: the tracks of the user, the library and the
//! separation model stay where they are.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{button, column, container, horizontal_space, row, text};
use iced::{Alignment, Element, Length};

use crate::app::cache::format_bytes;
use crate::app::{AppState, Message};
use crate::theme::{self, TOKENS};

/// The cache and the analysis section of the settings panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let numbers = numbers_section(state);
    let actions = actions_row(state);
    let clear = clear_section(state);
    let stems = stem_clear_section(state);

    column![numbers, actions, clear, stems]
        .spacing(8)
        .width(Length::Fill)
        .into()
}

/// The numbers of the cache.
///
/// The numbers come from the real library; a library that could not be
/// read says so instead of showing a zero.
fn numbers_section(state: &AppState) -> Element<'_, Message> {
    let parts: Vec<Element<'_, Message>> = numbers(state)
        .into_iter()
        .map(|(name, value)| {
            row![label(name), text(value).size(12).color(TOKENS.text)]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        })
        .collect();

    column(parts).spacing(4).width(Length::Fill).into()
}

/// The lines of the numbers of the cache.
///
/// Every line is a name and the value behind it.  The list is built
/// apart from the widgets, so that the wording of the panel can be
/// tested without a window.
fn numbers(state: &AppState) -> Vec<(String, String)> {
    let mut lines: Vec<(String, String)> = Vec::new();

    match state.cache_stats.as_ref() {
        Some(stats) => {
            lines.push(("Library".to_string(), plural(stats.total_tracks, "track")));
            lines.push((
                "Waveform cache".to_string(),
                format!(
                    "{} · {}",
                    plural(stats.cached_waveforms, "track"),
                    format_bytes(stats.waveform_bytes)
                ),
            ));
            lines.push((
                "Phrases".to_string(),
                plural(stats.cached_phrases, "section"),
            ));
            lines.push((
                "Beatgrids".to_string(),
                plural(stats.cached_beatgrids, "beatgrid"),
            ));
        }
        None => lines.push((
            "Cache".to_string(),
            "The numbers of the cache are not known yet.".to_string(),
        )),
    }

    lines.push((
        "Stem cache".to_string(),
        format_bytes(state.stems_cache_bytes),
    ));

    lines
}

/// A number and the word behind it, in the singular or in the plural.
fn plural(count: usize, word: &str) -> String {
    if count == 1 {
        format!("{count} {word}")
    } else {
        format!("{count} {word}s")
    }
}

/// The label of a line of the numbers.
fn label(name: String) -> Element<'static, Message> {
    container(text(name).size(12).color(TOKENS.text_muted))
        .width(Length::Fixed(160.0))
        .into()
}

/// The buttons of the section.
///
/// The analysis runs in the background, one track after the other; the
/// button shows how many tracks are still waiting.
fn actions_row(state: &AppState) -> Element<'_, Message> {
    let pending = state.pending_analysis_count();

    let analyse: Element<'_, Message> = if state.analysing {
        container(text("Analysing ...").size(12).color(TOKENS.text_muted))
            .padding(6)
            .into()
    } else {
        button(text(format!("Analyse {} pending", plural(pending, "track"))).size(12))
            .on_press(Message::AnalysePending)
            .style(theme::secondary_button_style())
            .into()
    };

    let refresh = button(text("Refresh Stats").size(12))
        .on_press(Message::RefreshCacheStats)
        .style(theme::secondary_button_style());

    row![refresh, analyse, horizontal_space()]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

/// The section that clears the waveform cache.
///
/// The clear happens in two steps: the first button asks, the second one
/// deletes.  The warning names what stays, so the user knows that no
/// track, no crate and no measurement is touched.
fn clear_section(state: &AppState) -> Element<'_, Message> {
    let mut parts: Vec<Element<'_, Message>> = vec![text(
        "The waveform cache holds the shape of the analysed files. It is built again the next time a track is loaded.",
    )
    .size(11)
    .color(TOKENS.text_muted)
    .into()];

    if state.cache_clear_confirmed {
        parts.push(
            text(warning_text(state))
                .size(11)
                .color(TOKENS.warning)
                .into(),
        );
        parts.push(
            row![
                button(text("Yes, clear the waveform cache").size(12))
                    .on_press(Message::ConfirmClearWaveformCache)
                    .style(theme::danger_button_style(true)),
                button(text("Keep the cache").size(12))
                    .on_press(Message::CancelClearWaveformCache)
                    .style(theme::secondary_button_style()),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
    } else {
        parts.push(
            button(text("Clear Waveform Cache").size(12))
                .on_press(Message::RequestClearWaveformCache)
                .style(theme::danger_button_style(false))
                .into(),
        );
    }

    if let Some(notice) = state.cache_notice.as_ref() {
        parts.push(text(notice.as_str()).size(11).color(TOKENS.text).into());
    }

    column(parts).spacing(6).width(Length::Fill).into()
}

/// The section that clears the stem cache.
///
/// The clear happens in two steps: the first button asks, the second one
/// deletes.  The warning names what stays, so the user knows that the
/// tracks, the library and the separation model are not touched.
fn stem_clear_section(state: &AppState) -> Element<'_, Message> {
    let mut parts: Vec<Element<'_, Message>> = vec![text(
        "The stem cache holds the separated stems of the tracks. It is built again the next time a track is separated.",
    )
    .size(11)
    .color(TOKENS.text_muted)
    .into()];

    if state.stems_cache_clear_confirmed {
        parts.push(
            text(
                "This deletes the separated stems of the cache. The tracks of the library, the tracks on the disk and the separation model are not touched.",
            )
            .size(11)
            .color(TOKENS.warning)
            .into(),
        );
        parts.push(
            row![
                button(text("Yes, clear the stem cache").size(12))
                    .on_press(Message::ConfirmClearStemCache)
                    .style(theme::danger_button_style(true)),
                button(text("Keep the stems").size(12))
                    .on_press(Message::CancelClearStemCache)
                    .style(theme::secondary_button_style()),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
    } else {
        parts.push(
            button(text("Clear Stem Cache").size(12))
                .on_press(Message::RequestClearStemCache)
                .style(theme::danger_button_style(false))
                .into(),
        );
    }

    column(parts).spacing(6).width(Length::Fill).into()
}

/// The warning that names what the clear does.
fn warning_text(state: &AppState) -> String {
    match state.cache_stats.as_ref() {
        Some(stats) => format!(
            "This deletes {} cached waveform(s) ({}). The tracks, the crates, the phrases, the beatgrids and the measurements of the library are not touched.",
            stats.cached_waveforms,
            format_bytes(stats.waveform_bytes)
        ),
        None => "This deletes the cached waveforms. The tracks, the crates, the phrases, the beatgrids and the measurements of the library are not touched.".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::{format_bytes, numbers};

    #[test]
    fn a_small_size_is_shown_in_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1023), "1023 B");
    }

    #[test]
    fn a_size_is_shown_in_the_unit_that_fits() {
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.00 GB");
    }

    #[test]
    fn a_size_is_rounded_to_one_decimal() {
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(2 * 1024 * 1024 + 512 * 1024), "2.5 MB");
    }

    #[test]
    fn the_readout_names_the_numbers_of_the_cache() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let paths = crate::app::BootstrapPaths {
            settings_file: directory.path().join("config").join("settings.toml"),
            defaults_file: None,
            schema_file: None,
            library_db: directory.path().join("data").join("library.db"),
            cache_root: directory.path().join("cache"),
        };
        let mut state = crate::app::bootstrap_with(&paths);
        state.cache_stats = Some(phairdj_library::LibraryCacheStats {
            total_tracks: 42,
            cached_waveforms: 42,
            waveform_bytes: 1_258_291,
            cached_phrases: 128,
            cached_beatgrids: 40,
        });
        state.stems_cache_bytes = 2 * 1024 * 1024;

        let lines = numbers(&state);

        assert_eq!(lines[0], ("Library".to_string(), "42 tracks".to_string()));
        assert_eq!(
            lines[1],
            (
                "Waveform cache".to_string(),
                "42 tracks · 1.2 MB".to_string()
            )
        );
        assert_eq!(
            lines[2],
            ("Phrases".to_string(), "128 sections".to_string())
        );
        assert_eq!(
            lines[3],
            ("Beatgrids".to_string(), "40 beatgrids".to_string())
        );
        assert_eq!(lines[4], ("Stem cache".to_string(), "2.0 MB".to_string()));
    }

    #[test]
    fn the_stem_cache_readout_is_empty_after_the_clear() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let paths = crate::app::BootstrapPaths {
            settings_file: directory.path().join("config").join("settings.toml"),
            defaults_file: None,
            schema_file: None,
            library_db: directory.path().join("data").join("library.db"),
            cache_root: directory.path().join("cache"),
        };
        let mut state = crate::app::bootstrap_with(&paths);

        // The stems of one track lie in the cache folder.
        let stems = paths.cache_root.join("stems").join("track-one");
        std::fs::create_dir_all(&stems).expect("the folder of the stems is created");
        std::fs::write(stems.join("vocals.flac"), [0_u8; 16]).expect("the stem is written");

        let _ = crate::app::update(&mut state, crate::app::Message::RefreshCacheStats);
        assert_eq!(
            numbers(&state)
                .into_iter()
                .find(|(name, _)| name == "Stem cache")
                .map(|(_, value)| value),
            Some("16 B".to_string())
        );

        // The clear asks twice: the first step only asks.
        let _ = crate::app::update(&mut state, crate::app::Message::RequestClearStemCache);
        assert!(state.stems_cache_clear_confirmed);
        assert!(stems.exists());

        let _ = crate::app::update(&mut state, crate::app::Message::ConfirmClearStemCache);

        assert_eq!(
            numbers(&state)
                .into_iter()
                .find(|(name, _)| name == "Stem cache")
                .map(|(_, value)| value),
            Some("0 B".to_string())
        );
    }
}
