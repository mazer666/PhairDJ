// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the files that are dropped onto the window.
//!
//! They cover the promises the window makes: a file that the studio
//! cannot decode is reported and left alone, a file that can be
//! decoded goes onto the deck that is free and the deck that would
//! take a dragged file is marked while the file hovers over the
//! window.

use super::{bootstrap_with, drop, AppState, BootstrapPaths, Message};

use std::path::Path;

use crate::dj::{DjMessage, DECK_A, DECK_B};

/// The paths of a start-up in a temporary directory.
fn temp_paths(directory: &Path) -> BootstrapPaths {
    BootstrapPaths {
        settings_file: directory.join("config").join("settings.toml"),
        defaults_file: None,
        schema_file: None,
        library_db: directory.join("data").join("library.db"),
        cache_root: directory.join("cache"),
    }
}

/// A window that was started in a temporary directory.
fn window() -> (tempfile::TempDir, AppState) {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    (directory, state)
}

#[test]
fn a_dropped_audio_file_goes_onto_deck_a() {
    let (_directory, mut state) = window();

    let _ = drop::handle_drop(&mut state, "/music/Blue Monday.flac".into());

    assert!(state.dj.deck(DECK_A).is_loaded());
    assert_eq!(state.dj.deck(DECK_A).title, "Blue Monday");
    assert!(!state.dj.deck(DECK_B).is_loaded());

    let notice = state.dj.last_notice().unwrap_or_default();
    assert!(notice.contains("Blue Monday.flac"), "{notice}");
    assert!(notice.contains("deck A"), "{notice}");
}

#[test]
fn a_dropped_file_that_is_not_audio_is_refused() {
    let (_directory, mut state) = window();

    let _ = drop::handle_drop(&mut state, "/music/cover.jpg".into());

    assert!(!state.dj.deck(DECK_A).is_loaded());
    assert!(!state.dj.deck(DECK_B).is_loaded());

    let error = state.last_error.clone().unwrap_or_default();
    assert!(error.contains("cover.jpg"), "{error}");
    assert!(error.contains("not an audio file"), "{error}");
}

#[test]
fn a_dropped_file_goes_onto_deck_b_when_deck_a_plays() {
    let (_directory, mut state) = window();

    // Deck A plays; deck B is idle.
    let _ = crate::dj::update(&mut state.dj, DjMessage::TogglePlay { deck: DECK_A });
    assert!(state.dj.deck(DECK_A).playing);

    let _ = drop::handle_drop(&mut state, "/music/Blue Monday.flac".into());

    assert!(!state.dj.deck(DECK_A).is_loaded());
    assert!(state.dj.deck(DECK_B).is_loaded());
    assert_eq!(state.dj.deck(DECK_B).title, "Blue Monday");

    let notice = state.dj.last_notice().unwrap_or_default();
    assert!(notice.contains("deck B"), "{notice}");
}

#[test]
fn a_file_that_hovers_over_the_window_marks_the_deck_it_would_land_on() {
    let (_directory, mut state) = window();

    let _ = drop::handle_file_hovered(&mut state, "/music/Blue Monday.flac".into());

    assert_eq!(state.drop_hover_deck, Some(DECK_A as usize));

    // Deck A plays, so the next file goes to deck B.
    let _ = crate::dj::update(&mut state.dj, DjMessage::TogglePlay { deck: DECK_A });

    let _ = drop::handle_file_hovered(&mut state, "/music/Blue Monday.flac".into());
    assert_eq!(state.drop_hover_deck, Some(DECK_B as usize));
}

#[test]
fn a_file_the_studio_cannot_load_marks_no_deck() {
    let (_directory, mut state) = window();

    let _ = drop::handle_file_hovered(&mut state, "/music/cover.jpg".into());

    assert_eq!(state.drop_hover_deck, None);
}

#[test]
fn the_deck_is_unmarked_when_the_files_leave_the_window() {
    let (_directory, mut state) = window();

    let _ = drop::handle_file_hovered(&mut state, "/music/Blue Monday.flac".into());
    assert_eq!(state.drop_hover_deck, Some(DECK_A as usize));

    let _ = drop::handle_files_hovered_left(&mut state);
    assert_eq!(state.drop_hover_deck, None);
}

#[test]
fn the_deck_is_unmarked_when_the_file_is_dropped() {
    let (_directory, mut state) = window();

    let _ = drop::handle_file_hovered(&mut state, "/music/Blue Monday.flac".into());
    assert_eq!(state.drop_hover_deck, Some(DECK_A as usize));

    let _ = drop::handle_drop(&mut state, "/music/Blue Monday.flac".into());
    assert_eq!(state.drop_hover_deck, None);
}

#[test]
fn the_window_reports_the_files_that_hover_over_it() {
    // The window events of the drag and drop are the ones the studio
    // listens to: the file that hovers and the files that leave.
    let hovered = crate::drop::window_event_message(
        iced::Event::Window(iced::window::Event::FileHovered(
            "/music/Blue Monday.flac".into(),
        )),
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
    );

    assert!(matches!(hovered, Some(Message::FileHovered(_))));

    let left = crate::drop::window_event_message(
        iced::Event::Window(iced::window::Event::FilesHoveredLeft),
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
    );

    assert!(matches!(left, Some(Message::FilesHoveredLeft)));

    // An event of the window that is no file event is left alone.
    let other = crate::drop::window_event_message(
        iced::Event::Window(iced::window::Event::Focused),
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
    );

    assert!(other.is_none());
}
