// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/lyrics.rs — the live lyrics of both decks (LYR-001, LYR-002).
//!
//! The panel shows the lyrics of the track on deck A and of the track on
//! deck B side by side.  Every column carries the title of the track,
//! the source the lyrics come from and the lines of the lyrics; the line
//! that is sung at the moment is marked, and the panel shows it above the
//! list as the live line (LYR-002).
//!
//! The panel reads the state of the studio; it never reads the disk.
//! The resolution of the lyrics happened in the studio, in the
//! background, on a worker thread.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{column, container, horizontal_space, row, scrollable, text};
use iced::{Alignment, Color, Element, Length};

use phairdj_lyrics::{LyricLine, Lyrics, LyricsSource};

use crate::app::{AppState, Message};
use crate::dj::{active_line_index, DECK_A, DECK_B};
use crate::theme::{self, TOKENS};

/// The height of the list of lines of one deck.
const LIST_HEIGHT: f32 = 380.0;

/// The width of one column of the panel.
const COLUMN_WIDTH: f32 = 460.0;

/// The lyrics of both decks.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let decks = row![deck_column(state, DECK_A), deck_column(state, DECK_B),]
        .spacing(12)
        .align_y(Alignment::Start);

    column![heading(), decks]
        .spacing(12)
        .width(Length::Fill)
        .into()
}

/// The heading of the panel.
fn heading() -> Element<'static, Message> {
    column![
        text("Live lyrics").size(16).color(TOKENS.text_bright),
        text("The lyrics come from the sidecar file next to the track or from the cache of PhairDJ. No request leaves this machine.")
            .size(11)
            .color(TOKENS.text_muted),
    ]
    .spacing(2)
    .into()
}

/// The column of one deck.
fn deck_column(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let head = row![
        container(text(deck.label()).size(10).color(accent))
            .padding(4)
            .style(theme::deck_chip_style(accent)),
        horizontal_space(),
        source_badge(deck.lyrics().map(|lyrics| lyrics.source)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let title = column![
        text(if deck.title.is_empty() {
            "No track on the deck"
        } else {
            deck.title.as_str()
        })
        .size(13)
        .color(TOKENS.text_bright),
        text(deck.artist.as_str()).size(10).color(TOKENS.text_muted),
    ]
    .spacing(2);

    let body = match deck.lyrics() {
        Some(lyrics) => line_list(state, index, lyrics),
        None => container(
            text(without_lyrics(deck.lyrics_notice()))
                .size(11)
                .color(TOKENS.text_subtle),
        )
        .height(Length::Fixed(LIST_HEIGHT))
        .width(Length::Fill)
        .into(),
    };

    container(
        column![head, title, live_line(state, index), body]
            .spacing(8)
            .width(Length::Fill),
    )
    .padding(12)
    .style(theme::deck_card_style(accent))
    .width(Length::Fixed(COLUMN_WIDTH))
    .into()
}

/// The text of a deck without lyrics.
fn without_lyrics(notice: Option<&str>) -> String {
    match notice {
        Some(notice) => notice.to_string(),
        // The resolution is still running: the panel says so instead of
        // claiming that there are no lyrics.
        None => "Looking for local lyrics…".to_string(),
    }
}

/// The line that is sung at the moment.
///
/// The line is the one that contains the playhead of the deck.  A deck
/// without timed lyrics has no line to show.
fn live_line(state: &AppState, index: u32) -> Element<'_, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    match deck.lyrics() {
        Some(lyrics) => {
            let position_ms = crate::dj::lyrics_position_ms(
                deck.position_frames,
                state.dj.sample_rate(),
                deck.tempo_ratio,
            );

            match lyrics.active_line(position_ms) {
                Some(line) => container(text(line.text.clone()).size(14).color(accent))
                    .padding(8)
                    .style(theme::deck_chip_style(accent))
                    .width(Length::Fill)
                    .into(),
                None => container(text("—").size(14).color(TOKENS.text_subtle))
                    .padding(8)
                    .width(Length::Fill)
                    .into(),
            }
        }
        None => container(text("—").size(14).color(TOKENS.text_subtle))
            .padding(8)
            .width(Length::Fill)
            .into(),
    }
}

/// The list of the lines of one deck.
fn line_list<'a>(state: &'a AppState, index: u32, lyrics: &'a Lyrics) -> Element<'a, Message> {
    let deck = state.dj.deck(index);
    let accent = deck_accent(index);

    let active = active_line_index(
        lyrics,
        deck.position_frames,
        state.dj.sample_rate(),
        deck.tempo_ratio,
    );

    let lines: Vec<Element<'_, Message>> = lyrics
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| line_row(line, Some(index) == active, accent))
        .collect();

    scrollable(column(lines).spacing(2).width(Length::Fill))
        .height(Length::Fixed(LIST_HEIGHT))
        .style(theme::scrollable_style())
        .into()
}

/// One line of the lyrics.
///
/// The line that is sung at the moment is the bright one; it wears the
/// colour of the deck, so the two decks can be told apart.
fn line_row(line: &LyricLine, active: bool, accent: Color) -> Element<'static, Message> {
    let time = text(time_label(line.start_ms)).size(9).color(if active {
        accent
    } else {
        TOKENS.text_subtle
    });
    let words = text(line.text.clone()).size(11).color(if active {
        TOKENS.text_bright
    } else {
        TOKENS.text_muted
    });

    let body = row![time, words].spacing(8).width(Length::Fill);

    if active {
        container(body)
            .padding(4)
            .style(theme::deck_chip_style(accent))
            .width(Length::Fill)
            .into()
    } else {
        container(body).padding(4).width(Length::Fill).into()
    }
}

/// The badge that names the source of the lyrics (LYR-002).
fn source_badge(source: Option<LyricsSource>) -> Element<'static, Message> {
    let mut label = match source {
        Some(source) => source.label().to_string(),
        None => "no source".to_string(),
    };

    if let Some(source) = source {
        if source.involved_network() {
            label.push_str(" · network");
        }
    }

    container(text(label).size(9).color(TOKENS.info))
        .padding(4)
        .style(theme::badge_style(theme::StatusBadge::Info))
        .into()
}

/// The time of a line, in minutes and seconds.
fn time_label(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// The colour of a deck.
fn deck_accent(index: u32) -> Color {
    if index == DECK_A {
        TOKENS.deck_a
    } else {
        TOKENS.deck_b
    }
}
