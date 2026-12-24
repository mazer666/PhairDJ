// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! midi/profile_tests.rs — the tests of the controller profiles.
//!
//! The tests cover the file of the user: the round trip of a profile,
//! the fallback of a damaged file and the permissions of the file.  They
//! cover the built-in presets as well: the user picks one and the
//! bindings of the controller change with it.

use super::binding::MidiBinding;
use super::controls::MidiTarget;
use super::map::MidiMap;
use super::profile::{ControllerPreset, MidiProfile, PROFILE_FILE_NAME};

/// The directory of a profile in a temporary directory.
fn profile_path(directory: &std::path::Path) -> std::path::PathBuf {
    directory.join(PROFILE_FILE_NAME)
}

// ---------------------------------------------------------------------------
// The round trip of a profile
// ---------------------------------------------------------------------------

#[test]
fn a_profile_survives_the_round_trip_through_the_file() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    let mut map = MidiMap::shipped_defaults();
    map.bind(
        MidiBinding::ControlChange { channel: 5, cc: 30 },
        MidiTarget::Crossfader,
    );
    map.unbind_target(MidiTarget::CueGain);

    let profile = MidiProfile::from_map(
        "My Controller",
        ControllerPreset::PhairDJDefault,
        map.controls(),
    );
    profile.save(&path).expect("the profile is written");

    let read = MidiProfile::load(&path)
        .expect("the profile is read")
        .expect("the profile is there");

    assert_eq!(read.name, "My Controller");
    assert_eq!(read.preset(), Some(ControllerPreset::PhairDJDefault));
    assert_eq!(read.to_map().assignments(), map.controls().assignments());
}

#[test]
fn a_profile_that_was_never_written_is_not_an_error() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    assert_eq!(MidiProfile::load(&path).expect("the profile is read"), None);
}

#[test]
fn a_damaged_profile_is_reported_and_never_guessed() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    std::fs::write(&path, "{ this is not a profile").expect("the file is written");

    let outcome = MidiProfile::load(&path);

    assert!(outcome.is_err(), "a damaged profile must be reported");
    let error = outcome.expect_err("the profile is damaged").to_lowercase();
    assert!(
        error.contains("damaged"),
        "the report names the damage: {error}"
    );
}

#[test]
fn a_profile_of_an_unknown_version_is_refused() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    std::fs::write(
        &path,
        r#"{"version": 99, "name": "x", "preset": "phairdj_default", "assignments": []}"#,
    )
    .expect("the file is written");

    let outcome = MidiProfile::load(&path);

    assert!(outcome.is_err(), "an unknown version must be refused");
    assert!(outcome
        .expect_err("the version is unknown")
        .contains("version"));
}

#[test]
fn the_file_of_the_profile_is_readable_by_the_owner_only() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    let profile = MidiProfile::from_map(
        "My Controller",
        ControllerPreset::PhairDJDefault,
        MidiMap::shipped_defaults().controls(),
    );
    profile.save(&path).expect("the profile is written");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mode = std::fs::metadata(&path)
            .expect("the file is there")
            .permissions()
            .mode();

        assert_eq!(mode & 0o777, 0o600, "the profile belongs to the user alone");
    }
}

#[test]
fn a_profile_never_leaves_a_temporary_file_behind() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = profile_path(directory.path());

    let profile = MidiProfile::from_map(
        "My Controller",
        ControllerPreset::PhairDJDefault,
        MidiMap::shipped_defaults().controls(),
    );
    profile.save(&path).expect("the profile is written");

    let leftovers: Vec<String> = std::fs::read_dir(directory.path())
        .expect("the directory is read")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();

    assert!(
        leftovers.is_empty(),
        "no temporary file is left: {leftovers:?}"
    );
}

// ---------------------------------------------------------------------------
// The built-in presets
// ---------------------------------------------------------------------------

#[test]
fn the_application_ships_at_least_two_presets() {
    assert!(ControllerPreset::all().len() >= 2);
}

#[test]
fn the_presets_have_a_name_and_an_identifier() {
    for preset in ControllerPreset::all() {
        assert!(!preset.label().is_empty());
        assert_eq!(ControllerPreset::from_id(preset.id()), Some(preset));
    }
}

#[test]
fn the_two_presets_bind_their_controls_differently() {
    let default = ControllerPreset::PhairDJDefault.bindings();
    let two_deck = ControllerPreset::TwoDeckStandard.bindings();

    assert_eq!(
        default.binding_for(MidiTarget::Fader { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 })
    );
    assert_eq!(
        two_deck.binding_for(MidiTarget::Fader { deck: 0 }),
        Some(MidiBinding::ControlChange { channel: 1, cc: 1 })
    );

    // The second preset knows fewer controls: the equaliser and the
    // trims of the shipped map are not part of it.
    assert_eq!(default.assignments().len(), 26);
    assert_eq!(two_deck.assignments().len(), 16);
    assert_eq!(
        two_deck.binding_for(MidiTarget::Eq { deck: 0, band: 0 }),
        None
    );
}

#[test]
fn a_preset_binds_every_control_it_names() {
    let two_deck = ControllerPreset::TwoDeckStandard.bindings();

    assert_eq!(
        two_deck.binding_for(MidiTarget::TogglePlay { deck: 1 }),
        Some(MidiBinding::Note {
            channel: 1,
            note: 37
        })
    );
    assert_eq!(
        two_deck.binding_for(MidiTarget::CueMix),
        Some(MidiBinding::ControlChange { channel: 1, cc: 7 })
    );
}
