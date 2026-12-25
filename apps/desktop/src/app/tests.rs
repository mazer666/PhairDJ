// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The tests of the application state.
//!
//! They live in their own file so that the module itself stays small
//! and readable; the behaviour they cover is the behaviour of the
//! application module.

use super::hotkeys::Hotkey;
use super::*;
use std::path::Path;

use phairdj_core::config::DirectoryPurpose;
use phairdj_core::TrackId;
use phairdj_library::{AnalysisState, Library, StemsState};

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

/// A track for the list.
fn track(title: &str, artist: &str) -> Track {
    Track {
        id: TrackId::new(),
        path: format!("/music/{title}.flac"),
        rel_path: None,
        title: Some(title.to_string()),
        artist: Some(artist.to_string()),
        album: Some("Album".to_string()),
        duration_ms: Some(180_000),
        bpm: None,
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: AnalysisState::Pending,
        stems_state: StemsState::Pending,
        content_hash: None,
        file_size_bytes: None,
        file_mtime_ms: None,
        loudness_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
        notes: None,
    }
}

#[test]
fn a_missing_database_starts_the_application() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let state = bootstrap_with(&paths);
    assert_eq!(state.track_count, 0);
    assert!(state.tracks.is_empty());
    // The database did not exist before the start; the library created
    // it, so the application has a clean, empty state.
    assert!(!state.database_present);
    assert!(state.library_path.exists());
}

#[test]
fn a_broken_database_is_reported_and_the_application_starts() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.library_db.parent().unwrap()).unwrap();
    std::fs::write(&paths.library_db, b"this is not a sqlite database").unwrap();

    let state = bootstrap_with(&paths);
    assert!(state
        .warnings
        .iter()
        .any(|warning| warning.contains("could not be opened")));
    assert_eq!(state.track_count, 0);
    assert!(state.tracks.is_empty());
}

#[test]
fn a_broken_user_file_is_reported_and_the_application_starts() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(&paths.settings_file, b"this is not = valid = toml").unwrap();

    let state = bootstrap_with(&paths);
    assert!(state
        .warnings
        .iter()
        .any(|warning| warning.contains("settings could not be loaded")));
    assert_eq!(state.track_count, 0);
}

#[test]
fn a_missing_music_folder_is_reported() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    // The music root is named explicitly: the default of the platform
    // (`~/Music`) exists on macOS and does not exist on Linux, and the
    // behaviour under test must not depend on the machine.
    let music = directory.path().join("music-that-does-not-exist");
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(
        &paths.settings_file,
        format!("[library]\nmusic_root = \"{}\"\n", music.display()),
    )
    .unwrap();

    let state = bootstrap_with(&paths);
    assert!(!state.music_root_present);
    assert!(state
        .warnings
        .iter()
        .any(|warning| warning.contains("does not exist yet")));
}

#[test]
fn an_existing_music_folder_is_not_reported_as_missing() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let music = directory.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(
        &paths.settings_file,
        format!("[library]\nmusic_root = \"{}\"\n", music.display()),
    )
    .unwrap();

    let state = bootstrap_with(&paths);
    assert!(state.music_root_present);
    assert_eq!(state.music_root, music);
}

#[test]
fn an_empty_library_is_reported_as_empty() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let state = bootstrap_with(&paths);
    let status = status_summary(&state);
    assert!(status.contains("scan your music folder"), "{status}");
}

#[test]
fn the_track_list_is_read_from_the_real_database() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    {
        let library = Library::open(&paths.library_db).unwrap();
        let mut value = track("Alpha", "Artist One");
        value.path = "/music/alpha.flac".to_string();
        library.insert_track(&value).unwrap();
        let mut other = track("Beta", "Artist Two");
        other.path = "/music/beta.flac".to_string();
        library.insert_track(&other).unwrap();
    }

    let state = bootstrap_with(&paths);
    assert_eq!(state.track_count, 2);
    assert_eq!(state.tracks.len(), 2);
    assert!(state.database_present);
}

#[test]
fn the_search_field_filters_the_loaded_tracks() {
    let mut state = bootstrap_with(&temp_paths(tempfile::tempdir().unwrap().path()));
    state.tracks = vec![track("Alpha", "One"), track("Beta", "Two")];
    state.set_filter("alph".to_string());
    assert_eq!(state.visible_tracks.len(), 1);
    assert_eq!(state.visible_tracks[0].title.as_deref(), Some("Alpha"));
}

#[test]
fn the_sort_column_changes_the_order_of_the_list() {
    let mut state = bootstrap_with(&temp_paths(tempfile::tempdir().unwrap().path()));
    state.tracks = vec![track("Beta", "Zeta"), track("Alpha", "Alpha")];
    state.set_sort(SortKey::Artist);
    assert_eq!(state.visible_tracks[0].artist.as_deref(), Some("Alpha"));
    state.set_sort(SortKey::Title);
    assert_eq!(state.visible_tracks[0].title.as_deref(), Some("Alpha"));
}

#[test]
fn a_scan_of_a_music_folder_reports_the_real_numbers() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let music = directory.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    std::fs::write(music.join("one.wav"), b"RIFFfake").unwrap();
    std::fs::write(music.join("two.wav"), b"RIFFfake2").unwrap();
    std::fs::write(music.join("notes.txt"), b"not audio").unwrap();

    let report = scan_music_folder(&paths.library_db, &music, &ScanOptions::default())
        .expect("the scan runs");
    assert_eq!(report.scanned_files, 3);
    assert_eq!(report.imported, 2);
    assert_eq!(report.skipped, 1);
    assert_eq!(report.duplicates, 0);
    assert!(report.failed.is_empty());
}

#[test]
fn a_second_scan_reports_the_files_as_duplicates() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let music = directory.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    std::fs::write(music.join("one.wav"), b"RIFFfake").unwrap();

    let first = scan_music_folder(&paths.library_db, &music, &ScanOptions::default()).unwrap();
    assert_eq!(first.imported, 1);
    let second = scan_music_folder(&paths.library_db, &music, &ScanOptions::default()).unwrap();
    assert_eq!(second.duplicates, 1);
    assert_eq!(second.imported, 0);
}

#[test]
fn a_scan_of_a_missing_folder_reports_the_reason() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let missing = directory.path().join("nowhere");
    let error = scan_music_folder(&paths.library_db, &missing, &ScanOptions::default())
        .expect_err("the scan fails");
    assert!(error.contains("nowhere"), "{error}");
}

#[test]
fn the_settings_are_written_to_the_user_file() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let mut settings = Settings::default();
    settings.library.music_root = "/music/here".to_string();

    save_settings(&settings, &paths.settings_file).expect("the settings are written");
    let text = std::fs::read_to_string(&paths.settings_file).unwrap();
    assert!(text.contains("/music/here"), "{text}");
}

#[test]
fn a_failing_settings_write_is_reported() {
    let directory = tempfile::tempdir().unwrap();
    let blocker = directory.path().join("blocker");
    std::fs::write(&blocker, b"not a directory").unwrap();
    let error = save_settings(&Settings::default(), &blocker.join("settings.toml"))
        .expect_err("the write fails");
    assert!(!error.is_empty());
}

#[test]
fn the_audio_settings_are_chosen_in_the_panel_and_written_to_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let mut state = bootstrap_with(&paths);

    let _ = update(&mut state, Message::AudioSampleRate(48_000));
    let _ = update(&mut state, Message::AudioBufferSize(256));

    assert_eq!(state.settings.audio.sample_rate, 48_000);
    assert_eq!(state.settings.audio.buffer_size, 256);

    save_settings(&state.settings, &paths.settings_file).expect("the settings are written");
    let text = std::fs::read_to_string(&paths.settings_file).unwrap();
    assert!(text.contains("sample_rate = 48000"), "{text}");
    assert!(text.contains("buffer_size = 256"), "{text}");
}

#[test]
fn the_engine_is_opened_with_the_sample_rate_of_the_settings() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(
        &paths.settings_file,
        "[audio]\nsample_rate = 96000\nbuffer_size = 512\n",
    )
    .unwrap();

    let state = bootstrap_with(&paths);

    assert_eq!(state.dj.sample_rate(), 96_000);
    assert_eq!(state.dj.buffer_size(), 512);
}

#[test]
fn the_decks_start_with_the_pitch_range_of_the_settings() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(&paths.settings_file, "[audio]\npitch_range_pct = 16.0\n").unwrap();

    let state = bootstrap_with(&paths);

    assert_eq!(state.dj.deck(0).pitch_range_pct, 16.0);
    assert_eq!(state.dj.deck(1).pitch_range_pct, 16.0);
}

#[test]
fn the_status_line_names_the_number_of_tracks() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));
    state.track_count = 42;
    let status = status_summary(&state);
    assert!(status.contains("42 tracks"), "{status}");
    assert!(status.contains("last scan: never"), "{status}");
}

#[test]
fn the_status_line_names_the_last_scan_and_the_last_error() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));
    state.track_count = 3;
    state.last_scan_at_ms = Some(1_700_000_000_000);
    state.last_error = Some("the scan failed".to_string());
    let status = status_summary(&state);
    assert!(status.contains("2023-11-14"), "{status}");
    assert!(status.contains("last error: the scan failed"), "{status}");
}

#[test]
fn the_hovered_row_is_cleared_only_when_it_is_the_hovered_one() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let first = TrackId::new();
    let second = TrackId::new();

    let _ = update(&mut state, Message::HoverTrackEntered(first));
    assert_eq!(state.hovered_track, Some(first));

    // Moving up the list enters the next row before it leaves the
    // previous one: the row that is left must not clear the new hover.
    let _ = update(&mut state, Message::HoverTrackEntered(second));
    let _ = update(&mut state, Message::HoverTrackLeft(first));
    assert_eq!(state.hovered_track, Some(second));

    let _ = update(&mut state, Message::HoverTrackLeft(second));
    assert_eq!(state.hovered_track, None);
}

#[test]
fn the_diagnostics_panel_knows_every_resolved_path() {
    let directory = tempfile::tempdir().unwrap();
    let paths = temp_paths(directory.path());
    let state = bootstrap_with(&paths);
    assert_eq!(state.diagnostics.settings_path, paths.settings_file);
    assert_eq!(state.diagnostics.library_database_path, paths.library_db);
    assert_eq!(state.diagnostics.directories.len(), 3);
    assert!(state
        .diagnostics
        .directories
        .iter()
        .any(|directory| directory.purpose == DirectoryPurpose::Cache));
}

#[test]
fn the_scan_options_follow_the_settings() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));
    state.settings.library.follow_symlinks = true;
    state.settings.library.ignore_files = vec!["*.tmp".to_string()];
    let options = state.scan_options();
    assert!(options.recursive);
    assert!(options.follow_symlinks);
    assert_eq!(options.ignore_globs, vec!["*.tmp".to_string()]);
}

#[test]
fn the_diagnostic_report_names_everything_doc_004_asks_for() {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    let report = crate::app::diagnostic_report(&state);
    let text = report.render();

    for expected in [
        "version:",
        "platform:",
        "audio backend:",
        "inference backend:",
        "configuration",
        "data paths",
        "library",
        "tracks:",
    ] {
        assert!(
            text.contains(expected),
            "the report must contain {expected}: {text}"
        );
    }
}

#[test]
fn the_exported_report_contains_no_track_path_and_no_audio_data() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));
    state.tracks = vec![Track {
        id: phairdj_core::TrackId::new(),
        path: "/music/private/secret-track.wav".to_string(),
        rel_path: None,
        title: Some("Secret".to_string()),
        artist: Some("Nobody".to_string()),
        album: None,
        duration_ms: Some(1000),
        bpm: None,
        key: None,
        imported_at: 0,
        analyzed_at: None,
        analysis_state: phairdj_library::AnalysisState::Pending,
        stems_state: phairdj_library::StemsState::Pending,
        content_hash: None,
        file_size_bytes: None,
        file_mtime_ms: None,
        loudness_lufs: None,
        peak_dbfs: None,
        true_peak_dbfs: None,
        notes: None,
    }];

    let report = crate::app::diagnostic_report(&state);
    let telemetry = state.dj.engine_telemetry_rows();
    let target = directory.path().join("diagnostics");
    let path = crate::app::write_diagnostic_dump(&report, &telemetry, &target)
        .expect("the dump is written");

    let text = std::fs::read_to_string(&path).expect("the dump can be read");
    assert!(
        !text.contains("secret-track.wav"),
        "the report must not contain a track path: {text}"
    );
    assert!(
        !text.contains("/music/private"),
        "the report must not contain the folder of a track: {text}"
    );
    assert!(
        text.contains("version:"),
        "the report must name the version"
    );
}

#[test]
fn the_exported_report_carries_the_live_telemetry_of_the_engine() {
    use crate::dj::EngineSnapshot;
    use phairdj_audio::StereoLevels;

    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // The truth of an engine that runs is written by hand: the test needs
    // no audio device to check what a bug report carries.
    let mut snapshot = EngineSnapshot::absent();
    snapshot.engine_present = true;
    snapshot.engine_running = true;
    snapshot.sample_rate = 44_100;
    snapshot.underruns = 3;
    snapshot.master_levels = StereoLevels {
        left: 0.5,
        right: 0.5,
    };
    snapshot.decks[0].position_frames = 44_100;
    snapshot.decks[0].playing = true;
    snapshot.decks[0].loop_region = Some((0, 22_050));
    snapshot.decks[0].slip_enabled = true;
    snapshot.decks[0].slip_frame = 44_100;

    state.dj.sync_from_engine_snapshot(&snapshot);

    let report = crate::app::diagnostic_report(&state);
    let telemetry = state.dj.engine_telemetry_rows();
    let target = directory.path().join("diagnostics");
    let path = crate::app::write_diagnostic_dump(&report, &telemetry, &target)
        .expect("the dump is written");

    let text = std::fs::read_to_string(&path).expect("the dump can be read");

    for expected in [
        "live audio telemetry",
        "Engine: running at 44100 Hz",
        "Underruns: 3",
        "Deck A transport: playing",
        "Deck A loop: 0 – 22050",
        "Deck A slip: on, hidden playhead 44100",
        "Recorder: idle",
    ] {
        assert!(
            text.contains(expected),
            "the report must carry the telemetry of the engine ({expected}): {text}"
        );
    }
}

#[test]
fn the_report_carries_every_row_of_the_telemetry() {
    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));

    let report = crate::app::diagnostic_report(&state);
    let telemetry = state.dj.engine_telemetry_rows();
    let text = super::report::render_report(&report, &telemetry);

    for (label, value) in &telemetry {
        assert!(
            text.contains(&format!("{label}: {value}")),
            "the report must carry the row {label}: {value}"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_exported_report_is_readable_by_the_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let state = bootstrap_with(&temp_paths(directory.path()));
    let report = crate::app::diagnostic_report(&state);
    let telemetry = state.dj.engine_telemetry_rows();
    let target = directory.path().join("diagnostics");
    let path = crate::app::write_diagnostic_dump(&report, &telemetry, &target)
        .expect("the dump is written");

    let mode = std::fs::metadata(&path)
        .expect("the dump exists")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(
        mode, 0o600,
        "the dump must not be readable by other accounts"
    );
}

#[test]
fn the_shortcuts_of_the_studio_are_the_keys_of_a_deck() {
    use iced::keyboard::key::Named;
    use iced::keyboard::Key;

    assert_eq!(
        hotkey_for(Key::Named(Named::F1)),
        Some(Hotkey::TogglePlayDeckA)
    );
    assert_eq!(
        hotkey_for(Key::Named(Named::F2)),
        Some(Hotkey::TogglePlayDeckB)
    );
    assert_eq!(
        hotkey_for(Key::Named(Named::F3)),
        Some(Hotkey::BeatJumpDeckABack)
    );
    assert_eq!(
        hotkey_for(Key::Named(Named::F4)),
        Some(Hotkey::BeatJumpDeckAForward)
    );
    assert_eq!(
        hotkey_for(Key::Named(Named::F5)),
        Some(Hotkey::JumpToCueDeckA)
    );
    assert_eq!(
        hotkey_for(Key::Named(Named::F6)),
        Some(Hotkey::JumpToCueDeckB)
    );
    assert_eq!(
        hotkey_for(Key::Named(Named::F7)),
        Some(Hotkey::BeatJumpDeckBBack)
    );
    assert_eq!(
        hotkey_for(Key::Named(Named::F8)),
        Some(Hotkey::BeatJumpDeckBForward)
    );
    assert_eq!(
        hotkey_for(Key::Named(Named::Escape)),
        Some(Hotkey::TogglePanicMute)
    );
}

#[test]
fn no_character_key_is_a_shortcut() {
    use iced::keyboard::Key;

    // A character key belongs to the search field; it never carries a
    // shortcut, so typing in the search field has no side effect.
    assert_eq!(hotkey_for(Key::Character("a".into())), None);
    assert_eq!(hotkey_for(Key::Character("1".into())), None);
    assert_eq!(hotkey_for(Key::Character(" ".into())), None);
}

#[test]
fn the_beat_jump_keys_move_the_decks_by_one_beat() {
    use iced::keyboard::key::Named;
    use iced::keyboard::Key;

    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    // F4 belongs to deck A: the studio answers for deck A.  The deck
    // has no tempo in this test, so the studio says that it cannot
    // move it — the deck it names is the proof that the key arrived.
    let _ = update(
        &mut state,
        Message::Hotkey(hotkey_for(Key::Named(Named::F4)).expect("F4 is a shortcut")),
    );

    let notice = state.dj.last_notice().unwrap_or_default();
    assert!(notice.contains("deck A"), "the notice was: {notice}");

    // F8 belongs to deck B.
    let _ = update(
        &mut state,
        Message::Hotkey(hotkey_for(Key::Named(Named::F8)).expect("F8 is a shortcut")),
    );

    let notice = state.dj.last_notice().unwrap_or_default();
    assert!(notice.contains("deck B"), "the notice was: {notice}");
}

#[test]
fn the_beat_jump_keys_of_the_two_decks_are_different() {
    use iced::keyboard::key::Named;
    use iced::keyboard::Key;

    // F3 and F4 belong to deck A, F7 and F8 to deck B: a DJ never
    // reaches for the same key twice in a row.
    let jumps = [
        (Named::F3, crate::dj::DECK_A as usize, -1),
        (Named::F4, crate::dj::DECK_A as usize, 1),
        (Named::F7, crate::dj::DECK_B as usize, -1),
        (Named::F8, crate::dj::DECK_B as usize, 1),
    ];

    for (key, deck, beats) in jumps {
        let hotkey = hotkey_for(Key::Named(key)).expect("the key is a shortcut");

        match hotkey_message(hotkey) {
            crate::dj::DjMessage::BeatJump {
                deck: got,
                beats: got_beats,
            } => {
                assert_eq!(got, deck, "the key {key:?} belongs to deck {deck}");
                assert_eq!(got_beats, beats, "the key {key:?} moves {beats} beats");
            }
            other => panic!("the key {key:?} did not reach a beat jump: {other:?}"),
        }
    }
}

#[test]
fn a_shortcut_reaches_the_studio() {
    let directory = tempfile::tempdir().unwrap();
    let mut state = bootstrap_with(&temp_paths(directory.path()));

    let _ = update(&mut state, Message::Hotkey(Hotkey::TogglePanicMute));
    assert!(state.dj.mixer().panic_mute);

    let _ = update(&mut state, Message::Hotkey(Hotkey::TogglePanicMute));
    assert!(!state.dj.mixer().panic_mute);
}

#[test]
fn the_window_opens_at_the_size_of_the_studio() {
    let settings = crate::window_settings();

    assert_eq!(settings.size.width, 1280.0);
    assert_eq!(settings.size.height, 840.0);

    let minimum = settings.min_size.expect("the window has a minimum size");
    assert_eq!(minimum.width, 1024.0);
    assert_eq!(minimum.height, 700.0);
}
