// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/lyrics.rs — the live lyrics of both decks (LYR-001, LYR-002).
//!
//! The panel shows the lyrics of the track on deck A and of the track on
//! deck B side by side.  Every column carries the title of the track,
//! the source the lyrics come from, the line that is sung at the moment
//! (NOW), the line that follows it (NEXT) and the lines of the lyrics.
//!
//! The NOW card is the heart of the panel: it is big, it is bright and it
//! wears the accent of its deck, so the DJ finds the current line at a
//! glance.  The NEXT line sits right beneath it and stays quiet.
//!
//! The list below follows the song: while the deck plays, the list shows
//! a window around the line that is sung, so the current line is always
//! in view and no scrolling is needed.  A paused deck shows all lines
//! instead, because a DJ who stops the track wants to read the text.
//!
//! The panel reads the state of the studio; it never reads the disk.
//! The resolution of the lyrics happened in the studio, in the
//! background, on a worker thread.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use std::ops::Range;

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

/// The number of lines the window shows above the line that is sung.
const LINES_BEFORE: usize = 4;

/// The number of lines the window shows below the line that is sung.
const LINES_AFTER: usize = 8;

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

    // The line that is sung at the moment: the line that holds the
    // playhead of the deck in the timeline of the track.
    let active = deck.lyrics().and_then(|lyrics| {
        active_line_index(
            lyrics,
            deck.position_frames,
            state.dj.sample_rate(),
            deck.tempo_ratio,
        )
    });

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
        Some(lyrics) => line_list(lyrics, active, deck.playing, accent),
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
        column![
            head,
            title,
            now_card(deck.lyrics(), active, accent),
            next_card(deck.lyrics(), active),
            body,
        ]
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

/// The card that shows the line that is sung at the moment.
///
/// The card is the most prominent element of the panel: the text is big
/// and bright, and the border wears the accent of the deck, so the two
/// decks can be told apart at a glance.
fn now_card(
    lyrics: Option<&Lyrics>,
    active: Option<usize>,
    accent: Color,
) -> Element<'static, Message> {
    let line = active.and_then(|index| lyrics.and_then(|lyrics| lyrics.lines.get(index)));

    match line {
        Some(line) => container(
            column![
                caption("NOW"),
                text(line.text.clone()).size(18).color(TOKENS.text_bright),
            ]
            .spacing(4),
        )
        .padding(10)
        .style(theme::lyrics_now_style(accent))
        .width(Length::Fill)
        .into(),
        None => container(
            column![caption("NOW"), text("—").size(18).color(TOKENS.text_subtle)].spacing(4),
        )
        .padding(10)
        .width(Length::Fill)
        .into(),
    }
}

/// The card that shows the line that follows the line that is sung.
///
/// The card stays quiet: the text is smaller and muted, because it is
/// the line the DJ is waiting for, not the one he is reading.
fn next_card(lyrics: Option<&Lyrics>, active: Option<usize>) -> Element<'static, Message> {
    let line = active.and_then(|index| lyrics.and_then(|lyrics| lyrics.lines.get(index + 1)));

    match line {
        Some(line) => container(
            column![
                caption("NEXT"),
                text(line.text.clone()).size(14).color(TOKENS.text_muted),
            ]
            .spacing(2),
        )
        .padding(8)
        .width(Length::Fill)
        .into(),
        None => container(
            column![
                caption("NEXT"),
                text("—").size(14).color(TOKENS.text_subtle)
            ]
            .spacing(2),
        )
        .padding(8)
        .width(Length::Fill)
        .into(),
    }
}

/// The caption of a card of the panel.
///
/// The caption names the card in small muted letters, so the DJ knows
/// what the two texts above the list mean.
fn caption(label: &'static str) -> iced::widget::Text<'static> {
    text(label).size(9).color(TOKENS.text_subtle)
}

/// The list of the lines of one deck.
///
/// While the deck plays, the list shows the window around the line that
/// is sung; a paused deck shows all lines.  The line that is sung is
/// marked in the list as well, so the DJ sees where he is inside the
/// text.
fn line_list(
    lyrics: &Lyrics,
    active: Option<usize>,
    playing: bool,
    accent: Color,
) -> Element<'static, Message> {
    let window = centered_window(window_anchor(active, playing), lyrics.lines.len());

    let lines: Vec<Element<'static, Message>> = lyrics.lines[window.clone()]
        .iter()
        .enumerate()
        .map(|(offset, line)| {
            let index = window.start + offset;
            line_row(line, active == Some(index), accent)
        })
        .collect();

    scrollable(column(lines).spacing(2).width(Length::Fill))
        .height(Length::Fixed(LIST_HEIGHT))
        .style(theme::scrollable_style())
        .into()
}

/// The line the window of the list is centred on.
///
/// A deck that plays follows the song: the window is centred on the
/// line that is sung.  A deck that is paused shows all lines, because a
/// DJ who stops the track wants to read the whole text.
fn window_anchor(active: Option<usize>, playing: bool) -> Option<usize> {
    if playing {
        active
    } else {
        None
    }
}

/// The window of lines the list shows.
///
/// The window holds the line that is sung, a few lines above it and more
/// lines below it, so the DJ reads ahead and still sees what was sung.
/// Without an active line the window is the whole text: nothing is cut
/// away while the track waits.
fn centered_window(active: Option<usize>, total: usize) -> Range<usize> {
    let Some(active) = active.filter(|active| *active < total) else {
        return 0..total;
    };

    let start = active.saturating_sub(LINES_BEFORE);
    let end = active
        .saturating_add(LINES_AFTER)
        .saturating_add(1)
        .min(total);

    start..end.max(start)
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

#[cfg(test)]
mod lyrics_tests;
