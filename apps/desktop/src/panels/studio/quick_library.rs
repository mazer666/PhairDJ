// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/quick_library.rs — the compact library of the studio.
//!
//! The quick library carries the same search field as the library
//! panel, so the search of the studio and the search of the library are
//! the same search.  Every track has a button for each deck, so a track
//! can be loaded straight into deck A or deck B.

use std::path::PathBuf;

use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};

use phairdj_library::Track;

use crate::app::{AppState, Message};
use crate::camelot;
use crate::dj::{DjMessage, LoadedTrack, DECK_A, DECK_B};
use crate::model;
use crate::theme::{self, TOKENS};

/// How many tracks the quick library of the studio shows.
const QUICK_TRACK_LIMIT: usize = 60;

/// The compact library at the bottom of the studio.
pub(super) fn quick_library(state: &AppState) -> Element<'_, Message> {
    let search = row![
        text("Search").size(11).color(TOKENS.text_muted),
        text_input("Title, artist or album", state.filter_text.as_str())
            .on_input(Message::FilterChanged)
            .style(theme::text_input_style())
            .width(Length::Fill),
        text(format!(
            "{} of {} track(s)",
            state.visible_tracks.len(),
            state.track_count
        ))
        .size(11)
        .color(TOKENS.text_muted),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let body: Element<'_, Message> = if state.visible_tracks.is_empty() {
        container(
            text(model::empty_library_notice())
                .size(12)
                .color(TOKENS.text_muted),
        )
        .padding(16)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into()
    } else {
        let rows: Vec<Element<'_, Message>> = state
            .visible_tracks
            .iter()
            .take(QUICK_TRACK_LIMIT)
            .map(|track| quick_track_row(state, track))
            .collect();

        container(scrollable(column(rows).spacing(2)).height(Length::Fixed(180.0)))
            .padding(8)
            .style(theme::toolbar_style())
            .width(Length::Fill)
            .into()
    };

    column![
        container(search)
            .padding(8)
            .style(theme::toolbar_style())
            .width(Length::Fill),
        body,
    ]
    .spacing(8)
    .width(Length::Fill)
    .into()
}

/// One track of the quick library, with a button for each deck.
///
/// The key of the track is shown as the badge of the Camelot wheel.  A
/// track whose key fits harmonically to one of the decks wears the
/// badge of a good state, so the DJ finds the tracks that go with what
/// is playing.
fn quick_track_row<'a>(state: &'a AppState, track: &Track) -> Element<'a, Message> {
    let loaded = LoadedTrack {
        path: PathBuf::from(track.path.clone()),
        title: model::track_title(track),
        artist: model::track_artist(track),
        bpm: track.bpm,
        key: track.key.clone(),
        track_id: Some(track.id),
        content_hash: track.content_hash.clone(),
    };

    let load_a = button(text("A").size(10).color(TOKENS.deck_a))
        .on_press(Message::Dj(DjMessage::LoadTrack {
            deck: DECK_A,
            track: loaded.clone(),
        }))
        .style(theme::deck_load_button_style(TOKENS.deck_a))
        .width(Length::Fixed(28.0));

    let load_b = button(text("B").size(10).color(TOKENS.deck_b))
        .on_press(Message::Dj(DjMessage::LoadTrack {
            deck: DECK_B,
            track: loaded.clone(),
        }))
        .style(theme::deck_load_button_style(TOKENS.deck_b))
        .width(Length::Fixed(28.0));

    let key = key_badge(track, fits_to_a_deck(state, track));

    row![
        text(model::track_title(track))
            .size(12)
            .color(TOKENS.text_bright),
        text(model::track_artist(track))
            .size(11)
            .color(TOKENS.text_muted),
        horizontal_space(),
        text(model::format_duration(track.duration_ms))
            .size(11)
            .color(TOKENS.text),
        text(model::format_bpm(track.bpm))
            .size(11)
            .color(TOKENS.text),
        key,
        load_a,
        load_b,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// The badge of the key of a track.
///
/// The badge of a track that fits harmonically to one of the decks
/// wears the colour of a good state.
fn key_badge(track: &Track, compatible: bool) -> Element<'static, Message> {
    let Some(label) = track.key.as_deref().and_then(camelot::badge) else {
        return container(text("—").size(11).color(TOKENS.text_subtle)).into();
    };

    if compatible {
        container(text(label).size(10).color(TOKENS.success))
            .padding(3)
            .style(theme::badge_style(theme::StatusBadge::Success))
            .into()
    } else {
        container(text(label).size(10).color(TOKENS.text)).into()
    }
}

/// The keys that are on the decks, as the reference of the harmonic fit.
fn deck_keys(state: &AppState) -> Vec<&str> {
    [DECK_A, DECK_B]
        .iter()
        .filter_map(|index| state.dj.deck(*index).key.as_deref())
        .collect()
}

/// True when the key of the track fits harmonically to one of the decks.
fn fits_to_a_deck(state: &AppState, track: &Track) -> bool {
    let Some(key) = track.key.as_deref() else {
        return false;
    };

    camelot::fits_any(key, &deck_keys(state))
}
