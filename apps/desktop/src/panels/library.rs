// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! panels/library.rs — the track list, the search field and the import.
//!
//! The panel shows the real content of the library: the tracks that were
//! read from the database, the result of the last scan and the state of
//! the database.
//!
//! The colours and the widget styles come from the token set of the
//! `theme` module.

use std::path::PathBuf;

use iced::widget::{
    button, column, container, horizontal_space, mouse_area, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};

use phairdj_library::{AnalysisState, Track};

use crate::app::{AppState, Message};
use crate::camelot;
use crate::dj::{DjMessage, LoadedTrack, LoudnessMeasurement, DECK_A, DECK_B};
use crate::model::{self, SortKey};
use crate::panels::library_manual_crates;
use crate::panels::library_smart_crates;
use crate::theme::{self, StatusBadge, TOKENS};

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
/// The width of the key column.
const KEY_WIDTH: f32 = 96.0;
/// The width of the loudness column.
const LOUDNESS_WIDTH: f32 = 84.0;
/// The width of the analysis column.
const STATE_WIDTH: f32 = 100.0;
/// The width of the button that loads a track onto deck A.
const LOAD_A_WIDTH: f32 = 34.0;
/// The width of the button that loads a track onto deck B.
const LOAD_B_WIDTH: f32 = 34.0;
/// The width of the button that loads a track onto the focused deck.
const LOAD_FOCUS_WIDTH: f32 = 40.0;
/// The width of the button that adds the track to a crate.
const CRATE_WIDTH: f32 = 58.0;
/// The width of the column with the buttons of the sampler pads.
const PAD_COLUMN_WIDTH: f32 = 116.0;
/// The width of the column with the button of the preview.
const PREVIEW_WIDTH: f32 = 72.0;
/// The width of the column with the grip of the drag.
const GRIP_WIDTH: f32 = 26.0;

/// The library panel.
pub fn view(state: &AppState) -> Element<'_, Message> {
    let search = container(row(search_row(state)).spacing(8).align_y(Alignment::Center))
        .padding(10)
        .style(theme::toolbar_style())
        .width(Length::Fill);

    let scan_action: Element<'_, Message> = if state.busy {
        container(text("Scanning ...").size(13).color(TOKENS.text_muted))
            .padding(6)
            .into()
    } else {
        button(text("Scan music folder").size(13))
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

    let actions = row(actions).spacing(8).align_y(Alignment::Center);

    let harmonic = harmonic_filter_row(state);

    let report = scan_report(state);

    // The manual crates of the user come first: they are the crates the
    // user filled by hand.  The smart crates follow.
    let mut crate_column = column![
        library_manual_crates::crate_row(state),
        library_smart_crates::crate_chips(state),
    ]
    .spacing(6)
    .width(Length::Fill);

    if let Some(hint) = library_manual_crates::crate_hint(state) {
        crate_column = crate_column.push(hint);
    }

    if let Some(hint) = library_smart_crates::crate_hint(state) {
        crate_column = crate_column.push(hint);
    }

    let crates = container(crate_column.push(library_smart_crates::tempo_inputs(state)))
        .padding(8)
        .style(theme::toolbar_style())
        .width(Length::Fill);

    let table = if state.visible_tracks.is_empty() {
        empty_notice(state)
    } else {
        scrollable(track_table(state))
            .height(Length::Fill)
            .style(theme::scrollable_style())
            .into()
    };

    column![search, crates, actions, harmonic, report, table]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The row of the search field.
///
/// The clear button only exists when there is something to clear: an
/// empty search field needs no button.
fn search_row(state: &AppState) -> Vec<Element<'_, Message>> {
    let mut widgets: Vec<Element<'_, Message>> = vec![
        text("Search").size(12).color(TOKENS.text_muted).into(),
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
                .width(Length::Fixed(26.0))
                .into(),
        );
    }

    widgets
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
fn harmonic_filter_row(state: &AppState) -> Element<'_, Message> {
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
fn scan_report(state: &AppState) -> Element<'_, Message> {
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

/// The table with the tracks.
fn track_table(state: &AppState) -> Element<'_, Message> {
    // The head of a column that can be sorted is a button: the DJ sorts
    // the list by clicking on the column, not by finding a setting.
    let header = row![
        header_cell(state, SortKey::Title, TITLE_WIDTH),
        header_cell(state, SortKey::Artist, ARTIST_WIDTH),
        header_cell(state, SortKey::Album, ALBUM_WIDTH),
        header_cell(state, SortKey::Duration, DURATION_WIDTH),
        header_cell(state, SortKey::Bpm, BPM_WIDTH),
        header_cell(state, SortKey::Key, KEY_WIDTH),
        header_cell(state, SortKey::Loudness, LOUDNESS_WIDTH),
        cell("Analysis".to_string(), STATE_WIDTH, TOKENS.text_muted),
        cell("Audition".to_string(), PREVIEW_WIDTH, TOKENS.text_muted),
        cell(
            "Deck".to_string(),
            LOAD_A_WIDTH + LOAD_B_WIDTH + LOAD_FOCUS_WIDTH + 16.0,
            TOKENS.text_muted
        ),
        cell("Pads".to_string(), PAD_COLUMN_WIDTH, TOKENS.text_muted),
        cell("Crate".to_string(), CRATE_WIDTH, TOKENS.text_muted),
    ]
    .spacing(8);

    let mut rows: Vec<Element<'_, Message>> = vec![container(header)
        .padding(6)
        .style(theme::table_header_style())
        .width(Length::Fill)
        .into()];

    for (index, track) in state.visible_tracks.iter().enumerate() {
        let hovered = state.hovered_track == Some(track.id);
        let compatible = fits_to_a_deck(state, track);
        let row = row![
            grip_cell(track),
            title_cell(track, state.dj.is_played(track.id)),
            cell(model::track_artist(track), ARTIST_WIDTH, TOKENS.text),
            cell(model::track_album(track), ALBUM_WIDTH, TOKENS.text_muted),
            cell(
                model::format_duration(track.duration_ms),
                DURATION_WIDTH,
                TOKENS.text
            ),
            cell(model::format_bpm(track.bpm), BPM_WIDTH, TOKENS.text),
            key_cell(track, compatible),
            cell(
                model::format_loudness(track.loudness_lufs),
                LOUDNESS_WIDTH,
                TOKENS.text,
            ),
            badge_cell(track.analysis_state, STATE_WIDTH),
            preview_cell(state, track),
            load_cell(track, state.dj.focused_deck()),
            crate::panels::sampler_pads::pad_buttons(&track.path),
            crate_cell(state, track),
        ]
        .spacing(8);

        rows.push(
            mouse_area(
                container(row)
                    .padding(6)
                    .style(theme::table_row_style(index % 2 == 1, hovered))
                    .width(Length::Fill),
            )
            .on_enter(Message::HoverTrackEntered(track.id))
            .on_exit(Message::HoverTrackLeft(track.id))
            .into(),
        );
    }

    column(rows).spacing(0).into()
}

/// The cell that holds the title of a track.
///
/// A track that played in this session wears a small badge in front of
/// its title, so that the DJ sees which tracks of the list he already
/// played.
fn title_cell(track: &Track, played: bool) -> Element<'static, Message> {
    let title = text(model::track_title(track))
        .size(12)
        .color(TOKENS.text_bright);

    if !played {
        return container(title).width(Length::Fixed(TITLE_WIDTH)).into();
    }

    row![played_badge(), title]
        .spacing(6)
        .width(Length::Fixed(TITLE_WIDTH))
        .into()
}

/// The badge that marks a track that played in this session.
///
/// The badge is the same in the library panel and in the quick library
/// of the studio: the DJ reads it the same way in both places.
pub(crate) fn played_badge() -> Element<'static, Message> {
    container(text("PLAYED").size(9).color(TOKENS.text_subtle))
        .padding(3)
        .style(theme::played_badge_style())
        .into()
}

/// The cell that holds the grip of the drag (LIB-010).
///
/// The grip takes the track in the hand of the DJ: the manual crates
/// become the targets of the drop.
fn grip_cell(track: &Track) -> Element<'static, Message> {
    let grip = container(text("\u{2261}").size(12).color(TOKENS.text_subtle))
        .width(Length::Fixed(GRIP_WIDTH));

    mouse_area(grip)
        .on_press(Message::DragTrackStarted(track.id))
        .into()
}

/// The cell that holds the button of the preview (LIB-010).
///
/// The button starts the preview of the track on the cue bus; the
/// button of the track that is previewed stops it again.  The running
/// preview wears the accent of the interface.
fn preview_cell(state: &AppState, track: &Track) -> Element<'static, Message> {
    let running = state.dj.previewing_track() == Some(track.id);
    let label = state.dj.preview_button_label(track.id);

    button(text(label).size(10).color(TOKENS.text_muted))
        .on_press(Message::PreviewTrack {
            track_id: track.id,
            path: PathBuf::from(track.path.clone()),
        })
        .style(theme::toggle_button_style(running, TOKENS.accent))
        .width(Length::Fixed(PREVIEW_WIDTH))
        .into()
}

/// The cell that holds the buttons that load the track onto a deck.
fn load_cell(track: &Track, focused_deck: usize) -> Element<'static, Message> {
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
        .width(Length::Fixed(LOAD_A_WIDTH));

    let load_b = button(text("B").size(10).color(TOKENS.deck_b))
        .on_press(Message::Dj(DjMessage::LoadTrack {
            deck: DECK_B,
            track: loaded.clone(),
        }))
        .style(theme::deck_load_button_style(TOKENS.deck_b))
        .width(Length::Fixed(LOAD_B_WIDTH));

    // The button that loads onto the deck that has the focus: the DJ
    // does not have to choose the deck for every track of the crate.
    let focus_deck = if focused_deck == 1 { DECK_B } else { DECK_A };
    let focus_letter = if focused_deck == 1 { "B" } else { "A" };
    let focus_accent = if focused_deck == 1 {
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
    .width(Length::Fixed(LOAD_FOCUS_WIDTH));

    row![load_a, load_b, load_focus]
        .spacing(4)
        .width(Length::Fixed(
            LOAD_A_WIDTH + LOAD_B_WIDTH + LOAD_FOCUS_WIDTH + 8.0,
        ))
        .into()
}

/// The cell that holds the button that adds the track to a crate.
///
/// Inside a crate the button removes the track from it again, so the
/// user does not have to leave the crate to take a track out of it.
fn crate_cell(state: &AppState, track: &Track) -> Element<'static, Message> {
    let message = if state.selected_manual_crate.is_some() {
        Message::RemoveTrackFromManualCrate(track.id)
    } else {
        Message::AddTrackToManualCrate(track.id)
    };
    let label = if state.selected_manual_crate.is_some() {
        "- Crate"
    } else {
        "+ Crate"
    };

    button(text(label).size(10).color(TOKENS.text_muted))
        .on_press(message)
        .style(theme::secondary_button_style())
        .width(Length::Fixed(CRATE_WIDTH))
        .into()
}

/// The cell that holds the key of the track.
///
/// The key is shown as the badge of the Camelot wheel.  A track whose
/// key fits harmonically to one of the decks wears the badge of a good
/// state: the DJ sees the tracks that go with what is playing.
fn key_cell(track: &Track, compatible: bool) -> Element<'static, Message> {
    let Some(label) = track.key.as_deref().and_then(camelot::badge) else {
        return container(text("—").size(12).color(TOKENS.text_subtle))
            .width(Length::Fixed(KEY_WIDTH))
            .into();
    };

    if compatible {
        container(text(label).size(11).color(TOKENS.success))
            .padding(4)
            .style(theme::badge_style(StatusBadge::Success))
            .width(Length::Fixed(KEY_WIDTH))
            .into()
    } else {
        container(text(label).size(11).color(TOKENS.text))
            .width(Length::Fixed(KEY_WIDTH))
            .into()
    }
}

/// True when the key of the track fits harmonically to one of the decks.
///
/// The keys on the decks are the reference of the fit; a deck without
/// a known key adds nothing to it.
fn fits_to_a_deck(state: &AppState, track: &Track) -> bool {
    model::track_fits_harmonically(track, &state.dj.deck_keys())
}

/// The head of a column of the table.
///
/// The head of a column that can be sorted is a button; the column the
/// list is sorted by wears the accent, so the DJ sees the order of the
/// list at a glance.
fn header_cell(state: &AppState, key: SortKey, width: f32) -> Element<'static, Message> {
    let selected = state.sort_key == key;
    let caption = if selected {
        format!("{} \u{25cf}", key.label())
    } else {
        key.label().to_string()
    };

    button(text(caption).size(12))
        .on_press(Message::SortBy(key))
        .style(theme::sort_header_button_style(selected))
        .width(Length::Fixed(width))
        .into()
}

/// One cell of the table.
fn cell(content: String, width: f32, color: iced::Color) -> Element<'static, Message> {
    container(text(content).size(12).color(color))
        .width(Length::Fixed(width))
        .into()
}

/// The cell that holds the status badge of a track.
fn badge_cell(state: AnalysisState, width: f32) -> Element<'static, Message> {
    let badge = badge_of(state);
    let label = model::analysis_state_label(state);

    container(text(label).size(11).color(badge.color()))
        .padding(4)
        .style(theme::badge_style(badge))
        .width(Length::Fixed(width))
        .into()
}

/// The badge that belongs to an analysis state.
fn badge_of(state: AnalysisState) -> StatusBadge {
    match state {
        AnalysisState::Pending => StatusBadge::Neutral,
        AnalysisState::Analysing => StatusBadge::Info,
        AnalysisState::Done => StatusBadge::Success,
        AnalysisState::Failed => StatusBadge::Danger,
    }
}

/// The notice shown when the list is empty.
fn empty_notice(state: &AppState) -> Element<'_, Message> {
    let notice = if state.tracks.is_empty() {
        model::empty_library_notice()
    } else {
        model::empty_filter_notice()
    };
    container(text(notice).size(14).color(TOKENS.text_muted))
        .padding(20)
        .into()
}
