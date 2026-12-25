// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! Tests of the state of the drawers of the studio.
//!
//! The drawers hold the secondary tools of the studio: the hot cue
//! pads, the effect rack, the loops, the grid editor and the stems of a
//! deck, and the sampler and the transition macros of the studio.  A
//! drawer that stands open is a choice of the DJ, so the state is a
//! setting of the user (`ui.deck_a_drawer`, `ui.deck_b_drawer` and
//! `ui.studio_drawer`), so that the next start of the application shows
//! the drawers the way they were left.
//!
//! The tests cover the default of the built-in settings, the default of
//! the shipped file, the file of the user, the refusal of a name that is
//! not a drawer and the round trip through the writer.

use super::*;

// ---------------------------------------------------------------------------
// The state of the drawers
// ---------------------------------------------------------------------------

#[test]
fn the_drawers_start_closed() {
    let settings = Settings::default();

    assert_eq!(settings.ui.deck_a_drawer, DeckDrawerState::None);
    assert_eq!(settings.ui.deck_b_drawer, DeckDrawerState::None);
    assert_eq!(settings.ui.studio_drawer, StudioDrawerState::None);
}

#[test]
fn the_shipped_defaults_ship_the_closed_drawers() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let missing = directory.path().join("missing.toml");

    let settings =
        Settings::load_with_user_file(Some(&shipped_defaults_path()), &missing).expect("load");

    assert_eq!(settings.ui.deck_a_drawer, DeckDrawerState::None);
    assert_eq!(settings.ui.deck_b_drawer, DeckDrawerState::None);
    assert_eq!(settings.ui.studio_drawer, StudioDrawerState::None);
}

#[test]
fn a_user_file_can_open_the_drawers() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(
        directory.path(),
        "[ui]\ndeck_a_drawer = \"fx\"\ndeck_b_drawer = \"stems\"\nstudio_drawer = \"macros\"\n",
    );

    let settings = Settings::load_with_user_file(None, &user_path).expect("load");

    assert_eq!(settings.ui.deck_a_drawer, DeckDrawerState::Fx);
    assert_eq!(settings.ui.deck_b_drawer, DeckDrawerState::Stems);
    assert_eq!(settings.ui.studio_drawer, StudioDrawerState::Macros);
}

#[test]
fn a_name_that_is_not_a_drawer_of_a_deck_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\ndeck_a_drawer = \"sampler\"\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.deck_a_drawer");
    assert!(expected.contains("allowed values"), "unexpected: {err}");
}

#[test]
fn a_name_that_is_not_a_drawer_of_the_studio_is_rejected() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let user_path = user_file(directory.path(), "[ui]\nstudio_drawer = \"cues\"\n");

    let err = Settings::load_with_user_file(None, &user_path).expect_err("must fail");
    let Error::Schema { key, expected, .. } = &err else {
        panic!("expected a schema violation, got {err}");
    };
    assert_eq!(key, "ui.studio_drawer");
    assert!(expected.contains("allowed values"), "unexpected: {err}");
}

#[test]
fn the_state_of_the_drawers_survives_a_toml_round_trip() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.ui.deck_a_drawer = DeckDrawerState::Cues;
    settings.ui.deck_b_drawer = DeckDrawerState::Grid;
    settings.ui.studio_drawer = StudioDrawerState::Sampler;
    settings.save_to(&path).expect("save");

    let reloaded = Settings::load_with_user_file(None, &path).expect("reload");

    assert_eq!(reloaded.ui.deck_a_drawer, DeckDrawerState::Cues);
    assert_eq!(reloaded.ui.deck_b_drawer, DeckDrawerState::Grid);
    assert_eq!(reloaded.ui.studio_drawer, StudioDrawerState::Sampler);
}

#[test]
fn the_state_of_the_drawers_is_part_of_the_shipped_schema() {
    let schema = Schema::from_path(&shipped_schema_path()).expect("read schema");
    let document = read_settings_document(&shipped_defaults_path()).expect("read defaults");

    let violations = schema::validate_document(
        &document,
        &schema,
        "config/defaults.toml",
        ValidationMode::Complete,
    );
    assert!(
        violations.is_empty(),
        "the shipped defaults must match the schema: {violations:?}"
    );
}

#[test]
fn the_state_of_the_drawers_is_written_with_the_names_of_the_file() {
    let directory = tempfile::tempdir().expect("tmpdir");
    let path = directory.path().join("settings.toml");

    let mut settings = Settings::default();
    settings.ui.deck_a_drawer = DeckDrawerState::Loops;
    settings.save_to(&path).expect("save");

    let text = std::fs::read_to_string(&path).expect("read the settings");
    assert!(text.contains("deck_a_drawer = \"loops\""), "{text}");
    assert!(text.contains("deck_b_drawer = \"none\""), "{text}");
    assert!(text.contains("studio_drawer = \"none\""), "{text}");
}
