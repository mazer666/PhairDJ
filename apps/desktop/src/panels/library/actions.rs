// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/library/actions.rs — the tools above the table of the library.
//!
//! The panel of the library carries a search field, the actions of the
//! library, the filter of the keys and the report of the last scan.
//! They are apart from the table of the tracks, because they do not
//! grow with the library.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message, TextField};
use crate::dj::DjMessage;
use crate::panels::field;
use crate::theme::{self, TOKENS};

/// The search field of the library.
pub(super) fn search_bar(state: &AppState) -> Element<'_, Message> {
    container(row(search_row(state)).spacing(8).align_y(Alignment::Center))
        .padding(10)
        .style(theme::toolbar_style())
        .width(Length::Fill)
        .into()
}

/// The row of the search field.
///
/// The clear button only exists when there is something to clear: an
/// empty search field needs no button.
fn search_row(state: &AppState) -> Vec<Element<'_, Message>> {
    let mut widgets: Vec<Element<'_, Message>> = vec![
        text("Search").size(12).color(TOKENS.text_muted).into(),
        field::text_field(
            TextField::LibrarySearch,
            text_input("Title, artist or album", state.filter_text.as_str())
                .on_input(Message::FilterChanged)
                .style(theme::text_input_style())
                .width(Length::Fill),
        ),
    ];

    if !state.filter_text.is_empty() {
        widgets.push(
            button(text("x").size(11).color(TOKENS.text_muted))
                .on_press(Message::ClearSearch)
                .style(theme::secondary_button_style())
                .width(Length::Fixed(26.0))
                .into(),
        );
    }

    widgets
}

/// The row of the actions of the library.
///
/// The buttons that are doing work right now wear the look of a busy
/// button: the DJ sees at a glance that the library is busy.
pub(super) fn actions_row(state: &AppState) -> Element<'_, Message> {
    let scan_action: Element<'_, Message> = if state.busy {
        container(text("Scanning ...").size(13).color(TOKENS.text_muted))
            .padding(6)
            .into()
    } else {
        button(text("Rescan").size(13))
            .on_press(Message::ScanMusicFolder)
            .style(theme::primary_button_style())
            .into()
    };

    let analyse_action: Element<'_, Message> = if state.analysing {
        container(text("Analysing ...").size(13).color(TOKENS.text_muted))
            .padding(6)
            .into()
    } else {
        button(
            text(format!(
                "Analyse {} pending",
                state.pending_analysis_count()
            ))
            .size(13),
        )
        .on_press(Message::AnalysePending)
        .style(theme::secondary_button_style())
        .into()
    };

    let mut actions: Vec<Element<'_, Message>> = vec![
        scan_action,
        analyse_action,
        button(text("Reload library").size(13))
            .on_press(Message::ReloadLibrary)
            .style(theme::secondary_button_style())
            .into(),
    ];

    // The button that forgets the played history only exists when the
    // session played something: an empty history needs no button.
    if let Some(reset) = reset_played_button(state) {
        actions.push(reset);
    }

    actions.push(horizontal_space().into());
    actions.push(
        text(format!(
            "{} of {} track(s) shown",
            state.visible_tracks.len(),
            state.track_count
        ))
        .size(11)
        .color(TOKENS.text_muted)
        .into(),
    );

    row(actions).spacing(8).align_y(Alignment::Center).into()
}

/// The button that forgets the tracks that played in this session.
///
/// The button only exists when the session played something: an empty
/// history needs no button.  The DJ calls it when he wants to play the
/// same track again.  The button is a small one: it sits in the row of
/// the actions of the library and must not draw the eye away from the
/// tracks.
fn reset_played_button(state: &AppState) -> Option<Element<'_, Message>> {
    if state.dj.played_tracks().is_empty() {
        return None;
    }

    Some(
        button(text("CLR PLAYED").size(11).color(TOKENS.text_muted))
            .on_press(Message::Dj(DjMessage::ResetPlayedHistory))
            .style(theme::secondary_button_style())
            .into(),
    )
}

/// The chip that switches the harmonic filter on and off.
///
/// The filter needs a reference: without a key on one of the decks it
/// could not decide which tracks fit.  The chip then stays quiet and
/// says why.
pub(super) fn harmonic_filter_row(state: &AppState) -> Element<'_, Message> {
    let available = !state.dj.deck_keys().is_empty();
    let label = if state.harmonic_filter {
        "Harmonic \u{25cf}"
    } else {
        "Harmonic"
    };

    let chip = button(text(label).size(11)).style(theme::chip_button_style(state.harmonic_filter));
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

/// The report of the last scan.
///
/// The report of the last cleanup of the orphan tracks stands below it:
/// the DJ must see what the cleanup did before he scans again.
pub(super) fn scan_report(state: &AppState) -> Element<'_, Message> {
    let mut parts: Vec<Element<'_, Message>> = Vec::new();

    if let Some(summary) = state.last_scan_summary.as_ref() {
        parts.push(text(summary.as_str()).size(12).color(TOKENS.text).into());
    } else {
        parts.push(
            text("No scan has been run yet.")
                .size(12)
                .color(TOKENS.text_muted)
                .into(),
        );
    }

    if let Some(notice) = state.cleanup_notice.as_ref() {
        parts.push(
            text(notice.as_str())
                .size(12)
                .color(TOKENS.text_muted)
                .into(),
        );
    }

    if !state.last_scan_failures.is_empty() {
        let failures = column(
            state
                .last_scan_failures
                .iter()
                .map(|line| text(line.as_str()).size(11).color(TOKENS.danger).into()),
        )
        .spacing(2);
        parts.push(
            container(scrollable(failures).height(Length::Fixed(90.0)))
                .padding(8)
                .style(theme::toolbar_style())
                .width(Length::Fill)
                .into(),
        );
    }

    column(parts).spacing(4).width(Length::Fill).into()
}
