// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/library.rs — the track list, the search field and the import.
//!
//! The panel shows the real content of the library: the tracks that were
//! read from the database, the result of the last scan and the state of
//! the database.

use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::model::{self, SortKey};

/// The width of the title column.
const TITLE_WIDTH: f32 = 260.0;
/// The width of the artist column.
const ARTIST_WIDTH: f32 = 180.0;
/// The width of the album column.
const ALBUM_WIDTH: f32 = 180.0;
/// The width of the duration column.
const DURATION_WIDTH: f32 = 70.0;
/// The width of the BPM column.
const BPM_WIDTH: f32 = 60.0;
/// The width of the analysis column.
const STATE_WIDTH: f32 = 90.0;

/// The library panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let search = row![
        text("Search").size(13),
        text_input("Title, artist or album", state.filter_text.as_str())
            .on_input(Message::FilterChanged)
            .width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let scan_action: Element<'_, Message> = if state.busy {
        text("Scanning ...").size(13).into()
    } else {
        button("Scan music folder")
            .on_press(Message::ScanMusicFolder)
            .into()
    };

    let actions = row![
        scan_action,
        button("Reload library").on_press(Message::ReloadLibrary),
        horizontal_space(),
        text(format!(
            "{} of {} track(s) shown",
            state.visible_tracks.len(),
            state.track_count
        ))
        .size(12),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let sorts = row(sort_buttons(state))
        .spacing(6)
        .align_y(Alignment::Center);

    let report = scan_report(state);

    let table = if state.visible_tracks.is_empty() {
        empty_notice(state)
    } else {
        scrollable(track_table(state)).height(Length::Fill).into()
    };

    column![search, actions, sorts, report, table]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The buttons that select the sort column.
fn sort_buttons(state: &AppState) -> Vec<Element<'_, Message>> {
    SortKey::all()
        .iter()
        .map(|key| {
            let label = if state.sort_key == *key {
                format!("{} \u{25cf}", key.label())
            } else {
                key.label().to_string()
            };
            button(text(label).size(12))
                .on_press(Message::SortBy(*key))
                .into()
        })
        .collect()
}

/// The report of the last scan.
fn scan_report(state: &AppState) -> Element<'_, Message> {
    let mut parts: Vec<Element<'_, Message>> = Vec::new();

    if let Some(summary) = state.last_scan_summary.as_ref() {
        parts.push(text(summary.as_str()).size(13).into());
    } else {
        parts.push(text("No scan has been run yet.").size(13).into());
    }

    if !state.last_scan_failures.is_empty() {
        let failures = column(
            state
                .last_scan_failures
                .iter()
                .map(|line| text(line.as_str()).size(12).into()),
        )
        .spacing(2);
        parts.push(
            container(scrollable(failures).height(Length::Fixed(90.0)))
                .width(Length::Fill)
                .into(),
        );
    }

    column(parts).spacing(4).width(Length::Fill).into()
}

/// The table with the tracks.
fn track_table(state: &AppState) -> Element<'_, Message> {
    let header = row![
        cell("Title".to_string(), TITLE_WIDTH),
        cell("Artist".to_string(), ARTIST_WIDTH),
        cell("Album".to_string(), ALBUM_WIDTH),
        cell("Time".to_string(), DURATION_WIDTH),
        cell("BPM".to_string(), BPM_WIDTH),
        cell("Analysis".to_string(), STATE_WIDTH),
    ]
    .spacing(8);

    let mut rows: Vec<Element<'_, Message>> = vec![header.into()];
    for track in state.visible_tracks.iter() {
        rows.push(
            row![
                cell(model::track_title(track), TITLE_WIDTH),
                cell(model::track_artist(track), ARTIST_WIDTH),
                cell(model::track_album(track), ALBUM_WIDTH),
                cell(model::format_duration(track.duration_ms), DURATION_WIDTH),
                cell(model::format_bpm(track.bpm), BPM_WIDTH),
                cell(
                    model::analysis_state_label(track.analysis_state).to_string(),
                    STATE_WIDTH,
                ),
            ]
            .spacing(8)
            .into(),
        );
    }

    column(rows).spacing(4).into()
}

/// One cell of the table.
fn cell(content: String, width: f32) -> Element<'static, Message> {
    container(text(content).size(12))
        .width(Length::Fixed(width))
        .into()
}

/// The notice shown when the list is empty.
fn empty_notice(state: &AppState) -> Element<'_, Message> {
    let notice = if state.tracks.is_empty() {
        model::empty_library_notice()
    } else {
        model::empty_filter_notice()
    };
    container(text(notice).size(14)).padding(20).into()
}
