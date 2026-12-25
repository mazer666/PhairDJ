// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! The tests of the state of the drawers of the studio.
//!
//! The drawers hold the secondary tools of the studio: the hot cue
//! pads, the effect rack, the loops, the grid editor and the stems of a
//! deck, and the sampler and the transition macros of the studio.  A
//! drawer that stands open is a choice of the DJ, so the state is a
//! setting of the user (`ui.deck_a_drawer`, `ui.deck_b_drawer` and
//! `ui.studio_drawer`), so that the next start of the application shows
//! the drawers the way they were left.
//!
//! The tests cover the two promises the state makes outside the window:
//!
//!   * the state of the settings file is the state the session starts
//!     with;
//!   * the state the DJ chooses is written into the settings file, so
//!     that the next start of PhairDJ shows the drawers the same way.

use std::path::Path;

use phairdj_core::config::{DeckDrawerState, StudioDrawerState};

use super::{
    bootstrap_with, drawer_state, save_settings, update, AppState, BootstrapPaths, Message,
};
use crate::drawers::{DeckDrawer, StudioDrawer};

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

/// A settings file with the given content.
fn write_settings(directory: &Path, contents: &str) -> std::path::PathBuf {
    let path = temp_paths(directory).settings_file;
    std::fs::create_dir_all(path.parent().expect("the folder of the settings"))
        .expect("create the folder of the settings");
    std::fs::write(&path, contents).expect("write the settings");
    path
}

/// The state of a start-up in a temporary directory.
fn temp_state(directory: &Path) -> AppState {
    bootstrap_with(&temp_paths(directory))
}

#[test]
fn the_drawers_start_closed_without_a_setting() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(directory.path(), "[ui]\ntarget_fps = 60\n");

    let state = temp_state(directory.path());

    assert_eq!(state.deck_drawer, [None, None]);
    assert_eq!(state.studio_drawer, None);
}

#[test]
fn the_drawers_of_the_settings_file_are_the_drawers_of_the_session() {
    let directory = tempfile::tempdir().expect("tmpdir");
    write_settings(
        directory.path(),
        "[ui]\ndeck_a_drawer = \"fx\"\ndeck_b_drawer = \"stems\"\nstudio_drawer = \"macros\"\n",
    );

    let state = temp_state(directory.path());

    assert_eq!(state.deck_drawer[0], Some(DeckDrawer::Fx));
    assert_eq!(state.deck_drawer[1], Some(DeckDrawer::Stems));
    assert_eq!(state.studio_drawer, Some(StudioDrawer::Macros));
}

#[test]
fn a_drawer_of_a_deck_is_opened_and_closed() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::ToggleDeckDrawer {
            deck: 0,
            drawer: DeckDrawer::Cues,
        },
    );

    assert_eq!(state.deck_drawer[0], Some(DeckDrawer::Cues));
    assert_eq!(state.settings.ui.deck_a_drawer, DeckDrawerState::Cues);
    assert_eq!(
        state.settings.ui.deck_b_drawer,
        DeckDrawerState::None,
        "the drawer of the second deck must not follow the first one"
    );

    let _ = update(
        &mut state,
        Message::ToggleDeckDrawer {
            deck: 0,
            drawer: DeckDrawer::Cues,
        },
    );

    assert_eq!(state.deck_drawer[0], None);
    assert_eq!(state.settings.ui.deck_a_drawer, DeckDrawerState::None);
}

#[test]
fn a_drawer_of_the_studio_is_opened_and_closed() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::ToggleStudioDrawer(StudioDrawer::Sampler),
    );

    assert_eq!(state.studio_drawer, Some(StudioDrawer::Sampler));
    assert_eq!(state.settings.ui.studio_drawer, StudioDrawerState::Sampler);

    let _ = update(
        &mut state,
        Message::ToggleStudioDrawer(StudioDrawer::Sampler),
    );

    assert_eq!(state.studio_drawer, None);
    assert_eq!(state.settings.ui.studio_drawer, StudioDrawerState::None);
}

#[test]
fn the_state_of_the_drawers_is_written_into_the_settings_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let paths = temp_paths(directory.path());
    let mut state = temp_state(directory.path());

    let _ = update(
        &mut state,
        Message::ToggleDeckDrawer {
            deck: 1,
            drawer: DeckDrawer::Loops,
        },
    );
    let _ = update(
        &mut state,
        Message::ToggleStudioDrawer(StudioDrawer::Macros),
    );

    // The file that is written carries the state of the drawers, and the
    // next start of the application reads it.
    let settings = drawer_state::settings_with_drawer_state(&state);
    save_settings(&settings, &paths.settings_file).expect("the settings are written");

    let text = std::fs::read_to_string(&paths.settings_file).expect("read the settings");
    assert!(text.contains("deck_b_drawer = \"loops\""), "{text}");
    assert!(text.contains("deck_a_drawer = \"none\""), "{text}");
    assert!(text.contains("studio_drawer = \"macros\""), "{text}");

    let state = temp_state(directory.path());
    assert_eq!(state.deck_drawer[1], Some(DeckDrawer::Loops));
    assert_eq!(state.studio_drawer, Some(StudioDrawer::Macros));
}
