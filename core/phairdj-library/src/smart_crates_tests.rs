// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the smart crates.
//!
//! They cover the four promises of the module: the crates of the user
//! are stored and restored, the migration to the version 5 keeps every
//! track of an older library, the rules of a crate are evaluated
//! correctly, and the crates that ship with the application are written
//! once and never again.

use phairdj_core::TrackId;

use crate::connect::Library;
use crate::schema::{self, Track};
use crate::smart_crates::{SmartCrate, SmartCrateFilter};

/// A library in a temporary directory, with its handle.
fn open_temp() -> (tempfile::TempDir, Library) {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let library = Library::open(directory.path().join("library.db")).expect("the library opens");
    (directory, library)
}

/// A track with the given title, tempo, key and loudness.
fn track(title: &str, bpm: Option<f32>, key: Option<&str>, loudness: Option<f32>) -> Track {
    let mut value = Track::new_from_path(format!("/music/{title}.flac"));
    value.title = Some(title.to_string());
    value.artist = Some("Artist".to_string());
    value.album = Some("Album".to_string());
    value.bpm = bpm;
    value.key = key.map(str::to_string);
    value.loudness_lufs = loudness;
    value
}

/// The titles of the given tracks.
fn titles(tracks: &[Track]) -> Vec<String> {
    tracks
        .iter()
        .map(|value| value.title.clone().unwrap_or_default())
        .collect()
}

// ---------------------------------------------------------------------------
// The crates of the user
// ---------------------------------------------------------------------------

#[test]
fn a_saved_crate_is_read_back_with_its_rules() {
    let (_directory, library) = open_temp();

    let filter = SmartCrateFilter {
        bpm_min: Some(120.0),
        bpm_max: Some(130.0),
        key_query: Some("Am".to_string()),
        text_query: Some("techno".to_string()),
        loudness_min_lufs: Some(-9.0),
        loudness_max_lufs: Some(-6.0),
    };
    let id = library
        .save_smart_crate("Friday Peak", &filter)
        .expect("the crate is saved");

    let crates = library.list_smart_crates().expect("the crates are read");
    let saved = crates
        .iter()
        .find(|value| value.id == id)
        .expect("the crate is in the list");

    assert_eq!(saved.name, "Friday Peak");
    assert_eq!(saved.filter, filter);
    assert!(!saved.is_default);
}

#[test]
fn a_crate_without_a_name_is_not_saved() {
    let (_directory, library) = open_temp();

    let error = library
        .save_smart_crate("   ", &SmartCrateFilter::empty())
        .expect_err("an empty name must fail");

    assert!(error.to_string().contains("must not be empty"), "{error}");
    // Only the shipped crates are in the library; the crate of the user
    // was not written.
    assert_eq!(library.list_smart_crates().expect("read").len(), 3);
}

#[test]
fn a_crate_can_be_changed() {
    let (_directory, library) = open_temp();
    let id = library
        .save_smart_crate("First", &SmartCrateFilter::bpm_range(100.0, 110.0))
        .expect("the crate is saved");

    let changed = library
        .update_smart_crate(id, "Second", &SmartCrateFilter::bpm_range(120.0, 130.0))
        .expect("the crate is changed");

    assert!(changed);
    let crate_: SmartCrate = library.get_smart_crate(id).expect("the crate is read");
    assert_eq!(crate_.name, "Second");
    assert_eq!(crate_.filter.bpm_min, Some(120.0));
}

#[test]
fn a_deleted_crate_is_gone_and_its_tracks_stay() {
    let (_directory, library) = open_temp();
    library
        .insert_track(&track("Stays", Some(128.0), None, None))
        .expect("the track is stored");
    let id = library
        .save_smart_crate("Temporary", &SmartCrateFilter::empty())
        .expect("the crate is saved");

    assert!(library
        .delete_smart_crate(id)
        .expect("the crate is deleted"));

    // The shipped crates are still there; only the crate of the user is
    // gone.  The track of the user is untouched.
    assert_eq!(library.list_smart_crates().expect("read").len(), 3);
    assert_eq!(library.count().expect("count"), 1);
}

#[test]
fn the_rules_of_a_crate_survive_a_restart() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let path = directory.path().join("library.db");
    let filter = SmartCrateFilter {
        bpm_min: Some(124.0),
        bpm_max: Some(126.0),
        key_query: Some("8A".to_string()),
        text_query: Some("peak".to_string()),
        loudness_min_lufs: Some(-8.0),
        loudness_max_lufs: Some(-5.0),
    };

    let id = {
        let library = Library::open(&path).expect("the library opens");
        library.save_smart_crate("Peak", &filter).expect("saved")
    };

    let library = Library::open(&path).expect("the library opens again");
    let crate_: SmartCrate = library.get_smart_crate(id).expect("the crate is read");
    assert_eq!(crate_.filter, filter);
}

#[test]
fn the_rules_of_a_crate_survive_a_round_trip_through_json() {
    let filter = SmartCrateFilter {
        bpm_min: Some(124.0),
        bpm_max: Some(126.0),
        key_query: Some("8A".to_string()),
        text_query: Some("peak".to_string()),
        loudness_min_lufs: Some(-8.0),
        loudness_max_lufs: Some(-5.0),
    };

    let text = serde_json::to_string(&filter).expect("the filter is written");
    let back: SmartCrateFilter = serde_json::from_str(&text).expect("the filter is read");

    assert_eq!(back, filter);
}

// ---------------------------------------------------------------------------
// The migration
// ---------------------------------------------------------------------------

#[test]
fn the_migration_to_the_version_five_keeps_every_track() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let path = directory.path().join("library.db");

    // A library of the version 4: the tables of the baseline and the
    // loudness columns, with three tracks in it.
    {
        let connection = rusqlite::Connection::open(&path).expect("the file opens");
        schema::apply_v1(&connection).expect("version 1");
        schema::apply_v2(&connection).expect("version 2");
        schema::apply_v3(&connection).expect("version 3");
        schema::apply_v4(&connection).expect("version 4");

        for title in ["One", "Two", "Three"] {
            let value = track(title, Some(128.0), Some("Am"), Some(-8.0));
            connection
                .execute(
                    "INSERT INTO tracks (
                        id, path, title, artist, album, bpm, key, imported_at, loudness_lufs
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    rusqlite::params![
                        value.id.to_string(),
                        value.path,
                        value.title,
                        value.artist,
                        value.album,
                        value.bpm,
                        value.key,
                        value.imported_at,
                        value.loudness_lufs,
                    ],
                )
                .expect("the track is stored");
        }

        connection
            .pragma_update(None, "user_version", 4)
            .expect("the version is written");
    }

    let library = Library::open(&path).expect("the library opens");
    assert_eq!(library.count().expect("count"), 3);

    let crates = library.list_smart_crates().expect("the crates are read");
    assert_eq!(crates.len(), 3, "the shipped crates are written");
}

#[test]
fn the_shipped_crates_are_written_once_and_never_again() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let path = directory.path().join("library.db");

    {
        let library = Library::open(&path).expect("the library opens");
        assert_eq!(library.list_smart_crates().expect("read").len(), 3);
    }

    // The second start must not write the shipped crates again.
    {
        let library = Library::open(&path).expect("the library opens again");
        assert_eq!(library.list_smart_crates().expect("read").len(), 3);
    }
}

#[test]
fn a_crate_the_user_deleted_does_not_come_back() {
    let directory = tempfile::tempdir().expect("the temporary directory exists");
    let path = directory.path().join("library.db");

    {
        let library = Library::open(&path).expect("the library opens");
        for crate_ in library.list_smart_crates().expect("read") {
            library
                .delete_smart_crate(crate_.id)
                .expect("the crate is deleted");
        }
        assert!(library.list_smart_crates().expect("read").is_empty());
    }

    let library = Library::open(&path).expect("the library opens again");
    assert!(
        library.list_smart_crates().expect("read").is_empty(),
        "the shipped crates must not return"
    );
}

#[test]
fn the_shipped_crates_carry_their_tempo_ranges() {
    let (_directory, library) = open_temp();
    let crates = library.list_smart_crates().expect("the crates are read");

    let warm_up = crates
        .iter()
        .find(|value| value.name.starts_with("Warm-Up"))
        .expect("the warm-up crate is there");
    assert_eq!(warm_up.filter.bpm_min, Some(95.0));
    assert_eq!(warm_up.filter.bpm_max, Some(118.0));
    assert!(warm_up.is_default);

    let peak = crates
        .iter()
        .find(|value| value.name.starts_with("Peak Time"))
        .expect("the peak crate is there");
    assert_eq!(peak.filter.bpm_min, Some(122.0));
    assert_eq!(peak.filter.bpm_max, Some(132.0));

    let high = crates
        .iter()
        .find(|value| value.name.starts_with("High Energy"))
        .expect("the high energy crate is there");
    assert_eq!(high.filter.bpm_min, Some(132.0));
    assert_eq!(high.filter.bpm_max, None);
}

// ---------------------------------------------------------------------------
// The rules of a crate
// ---------------------------------------------------------------------------

#[test]
fn a_tempo_rule_keeps_the_tracks_inside_the_range() {
    let (_directory, library) = open_temp();
    library
        .insert_track(&track("Slow", Some(100.0), None, None))
        .unwrap();
    library
        .insert_track(&track("Middle", Some(128.0), None, None))
        .unwrap();
    library
        .insert_track(&track("Fast", Some(140.0), None, None))
        .unwrap();

    let id = library
        .save_smart_crate("Tempo", &SmartCrateFilter::bpm_range(120.0, 132.0))
        .unwrap();

    let members = library.evaluate_smart_crate(id).unwrap();
    assert_eq!(titles(&members), vec!["Middle".to_string()]);
}

#[test]
fn a_tempo_rule_leaves_out_the_track_without_a_tempo() {
    let (_directory, library) = open_temp();
    library
        .insert_track(&track("Unknown", None, None, None))
        .unwrap();
    library
        .insert_track(&track("Known", Some(128.0), None, None))
        .unwrap();

    let id = library
        .save_smart_crate("Tempo", &SmartCrateFilter::bpm_range(120.0, 132.0))
        .unwrap();

    let members = library.evaluate_smart_crate(id).unwrap();
    assert_eq!(titles(&members), vec!["Known".to_string()]);
}

#[test]
fn a_key_rule_matches_the_name_and_the_code_of_the_wheel() {
    let (_directory, library) = open_temp();
    library
        .insert_track(&track("Minor", Some(128.0), Some("Am"), None))
        .unwrap();
    library
        .insert_track(&track("Wheel", Some(128.0), Some("8A"), None))
        .unwrap();
    library
        .insert_track(&track("Major", Some(128.0), Some("C"), None))
        .unwrap();

    let by_name = library
        .save_smart_crate(
            "By name",
            &SmartCrateFilter {
                key_query: Some("Am".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let by_code = library
        .save_smart_crate(
            "By code",
            &SmartCrateFilter {
                key_query: Some("8a".into()),
                ..Default::default()
            },
        )
        .unwrap();

    let named = titles(&library.evaluate_smart_crate(by_name).unwrap());
    assert_eq!(named.len(), 2, "{named:?}");
    assert!(named.contains(&"Minor".to_string()));
    assert!(named.contains(&"Wheel".to_string()));

    let coded = titles(&library.evaluate_smart_crate(by_code).unwrap());
    assert_eq!(coded.len(), 2, "{coded:?}");
}

#[test]
fn a_text_rule_matches_the_title_the_artist_and_the_album() {
    let (_directory, library) = open_temp();
    library
        .insert_track(&track("Peak Time", Some(128.0), None, None))
        .unwrap();

    let mut in_album = track("Other", Some(128.0), None, None);
    in_album.album = Some("Peak Time".to_string());
    library.insert_track(&in_album).unwrap();

    let id = library
        .save_smart_crate(
            "Text",
            &SmartCrateFilter {
                text_query: Some("peak time".into()),
                ..Default::default()
            },
        )
        .unwrap();

    let members = library.evaluate_smart_crate(id).unwrap();
    assert_eq!(members.len(), 2, "{:?}", titles(&members));
}

#[test]
fn a_loudness_rule_keeps_the_tracks_inside_the_range() {
    let (_directory, library) = open_temp();
    library
        .insert_track(&track("Quiet", Some(128.0), None, Some(-14.0)))
        .unwrap();
    library
        .insert_track(&track("Loud", Some(128.0), None, Some(-4.0)))
        .unwrap();
    library
        .insert_track(&track("Unmeasured", Some(128.0), None, None))
        .unwrap();

    let id = library
        .save_smart_crate(
            "Loudness",
            &SmartCrateFilter {
                loudness_min_lufs: Some(-9.0),
                loudness_max_lufs: Some(-6.0),
                ..Default::default()
            },
        )
        .unwrap();

    let members = library.evaluate_smart_crate(id).unwrap();
    assert!(members.is_empty(), "{:?}", titles(&members));
}

#[test]
fn the_database_and_the_pure_rule_name_the_same_tracks() {
    let (_directory, library) = open_temp();
    library
        .insert_track(&track("One", Some(100.0), Some("Am"), Some(-9.0)))
        .unwrap();
    library
        .insert_track(&track("Two", Some(128.0), Some("C"), Some(-6.0)))
        .unwrap();
    library
        .insert_track(&track("Three", Some(140.0), Some("8A"), Some(-12.0)))
        .unwrap();
    library
        .insert_track(&track("Four", None, None, None))
        .unwrap();

    let filter = SmartCrateFilter {
        bpm_min: Some(120.0),
        bpm_max: Some(135.0),
        key_query: Some("8A".to_string()),
        text_query: Some("o".to_string()),
        loudness_min_lufs: Some(-10.0),
        loudness_max_lufs: Some(-5.0),
    };

    let from_database = library.evaluate_smart_crate_filter(&filter).unwrap();
    let in_memory: Vec<Track> = library
        .search(&crate::search::Query {
            limit: Some(100),
            ..Default::default()
        })
        .unwrap()
        .into_iter()
        .filter(|value| filter.matches(value))
        .collect();

    assert_eq!(titles(&from_database), titles(&in_memory));
}

#[test]
fn a_crate_without_a_rule_holds_every_track() {
    let (_directory, library) = open_temp();
    library
        .insert_track(&track("One", Some(100.0), Some("Am"), Some(-9.0)))
        .unwrap();
    library
        .insert_track(&track("Two", None, None, None))
        .unwrap();

    let id = library
        .save_smart_crate("Everything", &SmartCrateFilter::empty())
        .unwrap();

    assert_eq!(library.evaluate_smart_crate(id).unwrap().len(), 2);
}

#[test]
fn the_description_of_a_crate_names_its_rules() {
    let filter = SmartCrateFilter {
        bpm_min: Some(122.0),
        bpm_max: Some(132.0),
        key_query: Some("Am".to_string()),
        text_query: Some("techno".to_string()),
        loudness_min_lufs: Some(-9.0),
        loudness_max_lufs: Some(-6.0),
    };

    let description = filter.describe();
    assert!(description.contains("122-132 BPM"), "{description}");
    assert!(description.contains("key Am"), "{description}");
    assert!(description.contains("techno"), "{description}");
    assert!(description.contains("LUFS"), "{description}");
}

#[test]
fn a_crate_of_an_unknown_number_is_reported() {
    let (_directory, library) = open_temp();

    let error = library
        .evaluate_smart_crate(404)
        .expect_err("an unknown crate must fail");

    assert!(error.to_string().contains("not found"), "{error}");
}

#[test]
fn the_id_of_a_saved_crate_is_not_taken_by_another_one() {
    let (_directory, library) = open_temp();

    let first = library
        .save_smart_crate("First", &SmartCrateFilter::empty())
        .unwrap();
    let second = library
        .save_smart_crate("Second", &SmartCrateFilter::empty())
        .unwrap();

    assert_ne!(first, second);
    assert_eq!(library.list_smart_crates().unwrap().len(), 5);
}

#[test]
fn the_track_id_of_a_crate_is_the_id_of_the_library() {
    let (_directory, library) = open_temp();
    let id = library
        .save_smart_crate("Named", &SmartCrateFilter::empty())
        .unwrap();

    let crate_: SmartCrate = library.get_smart_crate(id).unwrap();
    assert_eq!(crate_.id, id);
    assert_eq!(crate_.label(), "Named");
    assert!(crate_.filter().is_empty());
}

#[test]
fn a_track_without_a_tempo_does_not_belong_to_a_tempo_crate() {
    let value = track("Unknown", None, None, None);
    let filter = SmartCrateFilter::bpm_range(120.0, 130.0);

    assert!(!filter.matches(&value));
}

#[test]
fn the_key_of_a_track_without_one_does_not_match_a_key_rule() {
    let value = track("Unknown", Some(128.0), None, None);
    let filter = SmartCrateFilter {
        key_query: Some("Am".to_string()),
        ..Default::default()
    };

    assert!(!filter.matches(&value));
}

#[test]
fn a_track_id_is_not_needed_by_a_crate() {
    // The crates hold rules, not tracks: a crate never names a track.
    let value = Track {
        id: TrackId::new(),
        ..track("Named", Some(128.0), Some("Am"), Some(-8.0))
    };
    let filter = SmartCrateFilter {
        bpm_min: Some(120.0),
        key_query: Some("8A".to_string()),
        ..Default::default()
    };

    assert!(filter.matches(&value));
}
