// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/studio/quick_library.rs — the compact library of the studio.
//!
//! The quick library carries the same search field as the library
//! panel, so the search of the studio and the search of the library are
//! the same search.  Every track has a button for each deck, so a track
//! can be loaded straight into deck A or deck B, and a button that
//! loads onto the deck that has the focus.

use std::path::PathBuf;

use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};

use phairdj_library::Track;

use crate::app::{AppState, Message};
use crate::camelot;
use crate::dj::{DjMessage, LoadedTrack, LoudnessMeasurement, DECK_A, DECK_B};
use crate::model;
use crate::theme::{self, TOKENS};

/// How many tracks the quick library of the studio shows.
const QUICK_TRACK_LIMIT: usize = 60;

/// The row of the search field of the quick library.
///
/// The clear button only exists when there is something to clear: an
/// empty search field needs no button.
fn search_row(state: &AppState) -> Vec<Element<'_, Message>> {
    let mut widgets: Vec<Element<'_, Message>> = vec![
        text("Search").size(11).color(TOKENS.text_muted).into(),
        text_input("Title, artist or album", state.filter_text.as_str())
            .on_input(Message::FilterChanged)
            .style(theme::text_input_style())
            .width(Length::Fill)
            .into(),
    ];

    if !state.filter_text.is_empty() {
        widgets.push(
            button(text("x").size(11).color(TOKENS.text_muted))
                .on_press(Message::ClearSearch)
                .style(theme::secondary_button_style())
                .width(Length::Fixed(24.0))
                .into(),
        );
    }

    widgets.push(
        text(format!(
            "{} of {} track(s)",
            state.visible_tracks.len(),
            state.track_count
        ))
        .size(11)
        .color(TOKENS.text_muted)
        .into(),
    );

    widgets
}

/// The chip that switches the harmonic filter on and off.
///
/// The filter needs a reference: without a key on one of the decks it
/// could not decide which tracks fit.  The chip then stays quiet and
/// says why.
fn harmonic_filter_chip(state: &AppState) -> Element<'_, Message> {
    let available = !state.dj.deck_keys().is_empty();
    let label = if state.harmonic_filter {
        "Harmonic \u{25cf}"
    } else {
        "Harmonic"
    };

    let chip = button(text(label).size(10)).style(theme::chip_button_style(state.harmonic_filter));
    let chip = if available {
        chip.on_press(Message::ToggleHarmonicFilter)
    } else {
        chip
    };

    let hint = if available {
        "Only the tracks that fit to the keys on the decks."
    } else {
        "Load a track with a known key onto a deck to filter by key."
    };

    row![chip, text(hint).size(10).color(TOKENS.text_muted),]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
}

/// The tracks the quick library shows.
///
/// The list is the filtered list of the library: the quick library
/// shows the same tracks as the library panel, so a filter that is
/// switched on in the studio narrows the quick library down as well.
pub(crate) fn shown_tracks(state: &AppState) -> &[Track] {
    let limit = state.visible_tracks.len().min(QUICK_TRACK_LIMIT);
    &state.visible_tracks[..limit]
}

/// The compact library at the bottom of the studio.
pub(super) fn quick_library(state: &AppState) -> Element<'_, Message> {
    let search = row(search_row(state)).spacing(8).align_y(Alignment::Center);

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
        let rows: Vec<Element<'_, Message>> = shown_tracks(state)
            .iter()
            .map(|track| quick_track_row(state, track))
            .collect();

        container(scrollable(column(rows).spacing(2)).height(Length::Fixed(180.0)))
            .padding(8)
            .style(theme::toolbar_style())
            .width(Length::Fill)
            .into()
    };

    column![
        container(
            column![
                search,
                crate::panels::library_smart_crates::crate_chips(state),
                harmonic_filter_chip(state),
                text("P1 … P4 load the file of a track into a pad of the sampler.")
                    .size(10)
                    .color(TOKENS.text_subtle),
            ]
            .spacing(6),
        )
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
        loudness: LoudnessMeasurement::new(
            track.loudness_lufs,
            track.peak_dbfs,
            track.true_peak_dbfs,
        ),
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

    // The button that loads onto the deck that has the focus: the DJ
    // does not have to choose the deck for every track of the list.
    let focused = state.dj.focused_deck() == 1;
    let focus_deck = if focused { DECK_B } else { DECK_A };
    let focus_letter = if focused { "B" } else { "A" };
    let focus_accent = if focused {
        TOKENS.deck_b
    } else {
        TOKENS.deck_a
    };

    let load_focus = button(
        text(format!("→{focus_letter}"))
            .size(10)
            .color(focus_accent),
    )
    .on_press(Message::Dj(DjMessage::LoadTrack {
        deck: focus_deck,
        track: loaded.clone(),
    }))
    .style(theme::deck_load_button_style(focus_accent))
    .width(Length::Fixed(30.0));

    let key = key_badge(track, fits_to_a_deck(state, track));

    // A track that played in this session wears a small badge in front
    // of its title: the DJ sees what he already played without leaving
    // the studio.
    let title = text(model::track_title(track))
        .size(12)
        .color(TOKENS.text_bright);
    let title: Element<'a, Message> = if state.dj.is_played(track.id) {
        row![crate::panels::library::played_badge(), title]
            .spacing(6)
            .into()
    } else {
        title.into()
    };

    // The four buttons load the file of the track into a pad of the
    // performance sampler.
    let pads = crate::panels::sampler_pads::pad_buttons(&track.path);

    row![
        title,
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
        load_focus,
        pads,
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

/// True when the key of the track fits harmonically to one of the decks.
///
/// The keys on the decks are the reference of the fit; a deck without
/// a known key adds nothing to it.
fn fits_to_a_deck(state: &AppState, track: &Track) -> bool {
    model::track_fits_harmonically(track, &state.dj.deck_keys())
}
