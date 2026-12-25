// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/boot.rs — the start-up of the desktop shell.
//!
//! The start-up reads the settings, opens the library and builds the
//! state of the window.  It never fails the application: a broken
//! settings file, a missing database or a missing music folder is
//! reported as a warning and the window still opens.
//!
//! The code lives in its own file so that the application module stays
//! small enough to be read in one go.

use std::path::{Path, PathBuf};

use phairdj_core::config::{self, Diagnostics, DirectoryPurpose, ResolvedDirectory, Settings};
use phairdj_library::{Library, ManualCrate, Query, SmartCrate, Track};

use super::{locate_config_file, AppState, Panel, TRACK_LIST_LIMIT};
use crate::app::drawer_state;
use crate::app::keymap::Keymap;
use crate::app::library_scroll;
use crate::dj::{audio_configuration, engine_curve, DjState, MixerSession};
use crate::model::SortKey;

/// The paths the start-up needs.
///
/// The production start-up resolves them from the platform conventions
/// (see [bootstrap]); the tests build them from a temporary directory, so
/// no test ever touches a real user path.
#[derive(Debug, Clone)]
pub struct BootstrapPaths {
    /// The user settings file.
    pub settings_file: PathBuf,
    /// The shipped defaults file, when it exists.
    pub defaults_file: Option<PathBuf>,
    /// The schema file, when it exists.
    pub schema_file: Option<PathBuf>,
    /// The library database.
    pub library_db: PathBuf,
    /// The cache root, used when the settings do not name one.
    pub cache_root: PathBuf,
}

/// Start the application.
///
/// The settings are read, the library is opened and the tracks are
/// loaded.  A broken settings file, a missing database or a missing
/// music folder is reported as a warning: the application starts in any
/// case.
///
/// The error type is the one of `phairdj-core`; the only error it can
/// report is that the application directories cannot be determined.
pub fn bootstrap() -> phairdj_core::Result<AppState> {
    let diagnostics = config::diagnostics()?;
    let settings_path = config::user_settings_path()?;

    let paths = BootstrapPaths {
        settings_file: settings_path,
        defaults_file: locate_config_file("defaults.toml"),
        schema_file: locate_config_file("schema.json"),
        library_db: diagnostics.library_database_path.clone(),
        cache_root: diagnostics.cache_root.clone(),
    };

    let mut state = bootstrap_with(&paths);

    // The controller profile of the user lives in the configuration
    // directory of the platform, next to the settings.  The start-up
    // has already read the profile of the directory of the settings;
    // the profile is read again only when the two differ.
    if let Ok(path) = crate::midi::profile::user_profile_path() {
        if state.midi.profile_path() != Some(path.as_path()) {
            apply_controller_profile(&mut state, path);
        }
    }

    // The kit of the performance sampler lives in the same directory.
    // The same rule holds: the kit of the directory of the settings is
    // read again only when the two paths differ.
    if let Ok(path) = crate::dj::sampler_kit::user_sampler_kit_path() {
        if state.dj.sampler_kit_path() != Some(path.as_path()) {
            apply_sampler_kit(&mut state, path);
        }
    }

    Ok(state)
}

/// Read the kit of the performance sampler into the studio.
///
/// A kit that cannot be read is reported as a warning: the pads start
/// empty and the file of the user is left alone.
fn apply_sampler_kit(state: &mut AppState, path: PathBuf) {
    state.dj.set_sampler_kit_path(path.clone());

    match crate::dj::sampler_kit::load_kit(&path) {
        Ok(Some(kit)) => {
            let restore = state.dj.restore_sampler_kit(&kit);

            for (slot, missing) in restore.missing {
                state.warnings.push(format!(
                    "The sample of pad {} is not on the disk any more ({}).",
                    slot as usize + 1,
                    missing.display()
                ));
            }
        }
        Ok(None) => {}
        Err(error) => {
            // The kit of the user could not be read: it is not written
            // in this session, so the file stays as the user left it.
            state.dj.lock_sampler_kit();
            state.warnings.push(format!(
                "The sampler kit could not be read ({error}). The pads of the sampler start empty, and the kit is not written in this session."
            ));
        }
    }
}

/// Read the controller profile of the user into the MIDI hub.
///
/// A profile that cannot be read is reported as a warning: the
/// bindings that are shipped with the application stay in place.
fn apply_controller_profile(state: &mut AppState, path: PathBuf) {
    state.midi.set_profile_path(path);

    if let Err(error) = state.midi.load_profile() {
        state.warnings.push(format!(
            "The controller profile could not be read ({error}). The shipped bindings are used."
        ));
    }
}

/// Start the application with explicit paths.
///
/// This is the function the tests use; it never touches a real user
/// directory.
pub fn bootstrap_with(paths: &BootstrapPaths) -> AppState {
    let mut warnings: Vec<String> = Vec::new();

    // --- settings -------------------------------------------------------
    let settings =
        match Settings::load_with_user_file(paths.defaults_file.as_deref(), &paths.settings_file) {
            Ok(settings) => settings,
            Err(error) => {
                warnings.push(format!(
                    "The settings could not be loaded ({error}). The built-in defaults are used."
                ));
                Settings::default()
            }
        };

    // --- schema ---------------------------------------------------------
    let mut schema_validated = false;
    match paths.schema_file.as_ref() {
        Some(schema) if schema.exists() => match settings.validate_against_schema(schema) {
            Ok(()) => schema_validated = true,
            Err(error) => warnings.push(format!("The settings do not match the schema ({error}).")),
        },
        Some(schema) => warnings.push(format!(
            "The schema file {} was not found, the settings were not validated.",
            schema.display()
        )),
        None => {
            warnings.push("No schema file was found, the settings were not validated.".to_string())
        }
    }

    // --- keyboard map ----------------------------------------------------
    // The shipped map is embedded in the application; the file on the
    // disk and the copy of the user are read on top of it.
    let user_keymap = paths
        .settings_file
        .parent()
        .map(|directory| directory.join("keymap.toml"));
    let (keymap, keymap_warnings) = Keymap::load(
        locate_config_file("keymap.toml").as_deref(),
        user_keymap.as_deref(),
    );
    warnings.extend(keymap_warnings);

    // --- library --------------------------------------------------------
    let database_present = paths.library_db.exists();
    let mut tracks: Vec<Track> = Vec::new();
    let mut track_count: i64 = 0;
    let mut smart_crates: Vec<SmartCrate> = Vec::new();
    let mut manual_crates: Vec<ManualCrate> = Vec::new();

    match Library::open(&paths.library_db) {
        Ok(library) => {
            match library.count() {
                Ok(count) => track_count = count,
                Err(error) => {
                    warnings.push(format!("The number of tracks could not be read ({error})."))
                }
            }
            match library.search(&Query {
                limit: Some(TRACK_LIST_LIMIT),
                ..Query::default()
            }) {
                Ok(found) => tracks = found,
                Err(error) => warnings.push(format!("The track list could not be read ({error}).")),
            }
            // The smart crates are read at the start, so that the chips
            // of the library panel are there before the user asks for
            // them.
            match library.list_smart_crates() {
                Ok(found) => smart_crates = found,
                Err(error) => {
                    warnings.push(format!("The smart crates could not be read ({error})."))
                }
            }
            // The manual crates belong to the user; they are read at the
            // start as well, so that the chips of the library panel are
            // there before the user asks for them.
            match library.list_crates() {
                Ok(found) => manual_crates = found,
                Err(error) => {
                    warnings.push(format!("The manual crates could not be read ({error})."))
                }
            }
        }
        Err(error) => warnings.push(format!(
            "The library database could not be opened ({error})."
        )),
    }

    // --- paths ----------------------------------------------------------
    let user_config_dir = paths
        .settings_file
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let user_data_dir = paths
        .library_db
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    let cache_root = match settings.library.cache_root.trim() {
        "" => paths.cache_root.clone(),
        configured => config::expand_home(configured).unwrap_or_else(|_| PathBuf::from(configured)),
    };

    let diagnostics = Diagnostics {
        settings_path: paths.settings_file.clone(),
        library_database_path: paths.library_db.clone(),
        cache_root: cache_root.clone(),
        user_config_dir: user_config_dir.clone(),
        user_data_dir: user_data_dir.clone(),
        directories: vec![
            ResolvedDirectory::new(DirectoryPurpose::Settings, &user_config_dir),
            ResolvedDirectory::new(DirectoryPurpose::Library, &user_data_dir),
            ResolvedDirectory::new(DirectoryPurpose::Cache, &cache_root),
        ],
    };

    // --- audio -----------------------------------------------------------
    // The engine is opened with the sample rate, the buffer size, the
    // output device and the cue device of the settings; a value the
    // engine does not support is reported.  A device that is not there
    // any more is not fatal: the engine falls back to the device of the
    // system, the cue bus moves back into the main output and the
    // fallback is reported, so the application always starts.
    let audio = audio_configuration(&settings);
    warnings.extend(audio.warnings.iter().cloned());
    let pitch_range_pct = settings.audio.pitch_range_pct;
    let mut dj = DjState::with_audio(&audio, pitch_range_pct);
    // The ranges the tempo fader of a deck can be switched to come
    // from the settings of the user (DECK-006).
    dj.set_pitch_range_options(settings.audio.pitch_range_options());
    warnings.extend(dj.warnings().iter().cloned());

    // The curve of the crossfader belongs to the settings of the user
    // (MIXER-003): the engine gets it right away, so the session starts
    // with the curve the DJ mixes with.
    dj.set_crossfader_curve(engine_curve(settings.audio.crossfader_curve));

    // The controls of the mixer are settings of the user: the studio
    // starts with the mixer the DJ left (the split cue, the blend of the
    // cue bus, the gain of the cue bus and the gain of the master).
    dj.apply_mixer_session(&MixerSession::from(&settings.mixer));

    // The lyrics cache lives in the cache folder of the user, next to
    // the other data of the application.  The folder belongs to the user
    // and nothing in it is sent anywhere (LYR-001).
    dj.set_lyrics_cache_dir(cache_root.join("lyrics"));

    // The separated stems live in the cache folder of the user, next to
    // the other data of the application.  The folder belongs to the user
    // and nothing in it is sent anywhere (M5).
    dj.set_stems_cache_dir(cache_root.join("stems"));

    // The master mix recordings belong to the user: they live in the
    // music folder of the platform, or in the data folder of the
    // application when the machine has no music folder.  The folder
    // appears when the first recording starts (RECORD-001).
    match config::user_recordings_dir() {
        Ok(path) => dj.set_recordings_dir(path),
        Err(error) => warnings.push(format!(
            "The folder of the mix recordings could not be found ({error})."
        )),
    }

    // The separation takes the settings of the user: the number of
    // parallel jobs decides how much CPU the separation may take.
    dj.set_stems_settings(settings.stems.clone());

    // The auto gain takes the settings of the user as well: the target
    // loudness and the headroom decide how loud a track plays after it
    // was loaded onto a deck.
    dj.set_auto_gain_settings(&settings.audio.auto_gain());

    // The fallback tempo takes the settings of the user as well: the
    // beat-roll of a deck without an analysed tempo runs with it.
    dj.set_fallback_bpm(settings.audio.fallback_bpm());

    // The level meter of the master takes the settings of the user as
    // well: the floor of the scale, the threshold of the limiter, the
    // time of the peak hold and the time of the clip latch.
    dj.set_meter_settings(settings.audio.meter());

    // The clock of the studio takes the settings of the user as well:
    // the interval of the tick decides how often the engine is read and
    // how fast the meters fall.
    dj.set_tick_interval(settings.ui.studio_tick_interval());

    // The platter takes the settings of the user as well: the length of
    // the ramp of the vinyl brake and the range of the jog bend.
    dj.set_platter_settings(settings.platter.clone());

    // The warning about the end of a track takes the threshold of the
    // settings of the user: the readout of the deck and the alert of the
    // mixer share it.
    dj.set_ending_soon_seconds(settings.ui.ending_soon_seconds());

    // The time readout of the decks starts in the mode the DJ chose
    // last; the mode was written into the settings when the DJ clicked
    // on the readout.
    dj.set_time_remaining_mode(settings.ui.time_remaining_mode());

    // The phase waveform strip starts in the zoom level the DJ chose
    // last; the level was written into the settings when the DJ zoomed
    // the strip.
    dj.set_phase_zoom_factor(settings.ui.phase_zoom_factor());

    // The kit of the performance sampler lives next to the settings, so
    // that the tests of the start-up never touch a real user directory.
    // The pads of the user are restored from it: their gain, their loop
    // and their choke are set right away, and the samples of the pads
    // whose file is on the disk are decoded in the background.
    let kit_path = paths
        .settings_file
        .parent()
        .map(|directory| directory.join(crate::dj::sampler_kit::SAMPLER_KIT_FILE_NAME))
        .unwrap_or_else(|| PathBuf::from(crate::dj::sampler_kit::SAMPLER_KIT_FILE_NAME));
    dj.set_sampler_kit_path(kit_path.clone());

    match crate::dj::sampler_kit::load_kit(&kit_path) {
        Ok(Some(kit)) => {
            let restore = dj.restore_sampler_kit(&kit);

            for (slot, missing) in restore.missing {
                warnings.push(format!(
                    "The sample of pad {} is not on the disk any more ({}).",
                    slot as usize + 1,
                    missing.display()
                ));
            }
        }
        Ok(None) => {}
        Err(error) => {
            // The kit of the user could not be read: it is not written
            // in this session, so the file stays as the user left it.
            dj.lock_sampler_kit();
            warnings.push(format!(
                "The sampler kit could not be read ({error}). The pads of the sampler start empty, and the kit is not written in this session."
            ));
        }
    }

    // The output devices of the system are read once at the start; the
    // settings panel reads them again when the user asks for it.
    let output_devices = phairdj_audio::list_output_devices();

    // The agent bridge: the audit log lives in the user data directory
    // next to the library of the user.  A log that cannot be written
    // does not stop the application; the calls are still audited for
    // the session.
    let mcp = match crate::mcp::McpBridge::new(&user_data_dir, &paths.library_db) {
        Ok(bridge) => bridge,
        Err(error) => {
            warnings.push(format!(
                "The audit log of the agent could not be prepared ({error}). The log stays in memory."
            ));
            crate::mcp::McpBridge::in_memory(&user_data_dir, &paths.library_db)
        }
    };

    // The quick library of the studio stands compact or expanded, as the
    // user left it the last time: the state is a setting of the user,
    // not a choice of the session.
    let quick_library_expanded = settings.ui.quick_library_expanded;

    // The drawers of the decks and of the studio stand the way the DJ
    // left them: the state is a setting of the user, not a choice of the
    // session.
    let (deck_drawer, studio_drawer) = drawer_state::drawers_from_settings(&settings);

    let mut state = AppState {
        music_root: PathBuf::new(),
        music_root_input: settings.library.music_root.clone(),
        music_root_present: false,
        settings,
        settings_path: paths.settings_file.clone(),
        defaults_path: paths.defaults_file.clone(),
        schema_path: paths.schema_file.clone(),
        schema_validated,
        diagnostics,
        library_path: paths.library_db.clone(),
        database_present,
        cache_root,
        tracks: Vec::new(),
        visible_tracks: Vec::new(),
        filter_text: String::new(),
        harmonic_filter: false,
        focused_key_filter: false,
        sort_key: SortKey::Title,
        smart_crates,
        selected_smart_crate: None,
        manual_crates,
        selected_manual_crate: None,
        manual_crate_name_input: String::new(),
        manual_crate_members: std::collections::HashMap::new(),
        bpm_min_input: String::new(),
        bpm_max_input: String::new(),
        track_count,
        last_scan_at_ms: None,
        last_scan_summary: None,
        last_scan_failures: Vec::new(),
        last_error: None,
        warnings,
        settings_notice: None,
        // No write of the settings has been taken over yet: the first
        // answer of the writer is the newest one.
        latest_saved_sequence: 0,
        panel: Panel::Studio,
        // The reference of the shortcuts closes back to the studio when
        // it is opened from there.
        panel_before_shortcuts: Panel::Studio,
        // The map of the window is the live map: the reference of the
        // shortcuts shows its bindings.
        keymap,
        // The reference of the shortcuts opens with an empty search and
        // with no binding that waits for a new key.
        shortcuts_search: String::new(),
        // No text field has the keyboard of the DJ when the window
        // opens, and the mouse has not done anything yet.
        typing_field: None,
        mouse_gesture: crate::app::MouseGesture::Idle,
        double_click: crate::app::DoubleClick::new(),
        shortcuts_rebind: None,
        shortcuts_filter: crate::app::ShortcutsFilter::All,
        pending_shortcut_conflict: None,
        shortcuts_notice: None,
        busy: false,
        dump_path: None,
        // The bridge of the agent starts in the default-deny mode: no
        // tool is reachable until the user grants an access.
        mcp,
        mcp_audit_export: None,
        hovered_track: None,
        // No track is selected when the window opens: the DJ selects
        // the first track himself.
        selected_track: None,
        // The place of the selected track in the list is not known
        // before a track is selected.
        selected_index: None,
        // The lists of tracks have not been measured yet; the shell
        // learns their size from the panels.
        library_scroll: library_scroll::ListScroll::new(),
        quick_library_scroll: library_scroll::ListScroll::new(),
        // The studio starts its own engine; a machine without an audio
        // device gets a studio without sound, never a crash.  The
        // engine uses the audio configuration of the settings.
        dj,
        // The output devices the system offers for the audio stream.
        output_devices,
        analysis_queue: Vec::new(),
        analysing: false,
        // The MIDI hub starts its worker thread; a machine without a
        // MIDI subsystem simply has no device in its list.
        midi: crate::midi::MidiHub::new(),
        // Nothing is dragged over the window when it opens.
        drop_hover_deck: None,
        // The separation model is not downloaded when the application
        // starts: the download is an explicit action of the user.
        stems_model_sender: None,
        stems_model_downloading: false,
        stems_model_progress: 0.0,
        stems_model_notice: None,
        // The numbers of the cache are read when the settings panel asks
        // for them; the panel shows that they are not known yet.
        cache_stats: None,
        stems_cache_bytes: 0,
        cache_clear_confirmed: false,
        stems_cache_clear_confirmed: false,
        cache_notice: None,
        // No cleanup has run yet: the library has no orphans that the
        // DJ knows of.
        cleanup_notice: None,
        // Nothing is dragged and no crate is a target when the window
        // opens (LIB-010).
        dragged_track: None,
        crate_drop_target: None,
        // No fader of the mixer waits to be written when the window
        // opens; the controls of the mixer come from the file of the
        // user.
        mixer_session_dirty_at: None,
        mixer_session_writes: 0,
        // The drawers stand the way the DJ left them: the decks show
        // what a DJ plays with, and the secondary tools wait in their
        // tab - unless the file of the user says otherwise.
        deck_drawer,
        studio_drawer,
        // The quick library stands compact at the bottom of the studio:
        // the decks, the mixer and the library fit into the window of
        // 840 pixels without a scroll.  A user who browses the crates
        // and the tracks opens it; the choice is read from the settings.
        quick_library_expanded,
    };

    // The studio reads and writes the beatgrids of the library.
    state.dj.set_library_path(paths.library_db.clone());

    // The controller profile of the user lives next to the settings, so
    // that the tests of the start-up never touch a real user directory.
    let profile_path = paths
        .settings_file
        .parent()
        .map(|directory| directory.join(crate::midi::profile::PROFILE_FILE_NAME))
        .unwrap_or_else(|| PathBuf::from(crate::midi::profile::PROFILE_FILE_NAME));
    apply_controller_profile(&mut state, profile_path);

    // The macros of the user live next to the library of the user, in
    // the application-support area (MACRO-002).
    state
        .dj
        .set_macro_root(crate::dj::macro_root_in(&user_data_dir));
    state.dj.refresh_macro_list();

    state.resolve_music_root();
    state.tracks = tracks;
    // The window starts at the top of the list: there is no scroll to
    // follow yet.
    let _ = state.recompute_visible();

    if !state.music_root_present {
        state.warnings.push(format!(
            "The music folder {} does not exist yet.",
            state.music_root.display()
        ));
    }

    state
}

/// A state for the case where the platform directories are unknown.
///
/// The application still starts: the paths are relative to the working
/// directory and the problem is reported in the panels.
pub fn fallback_state(reason: &str) -> AppState {
    let paths = BootstrapPaths {
        settings_file: PathBuf::from("PhairDJ").join("settings.toml"),
        defaults_file: locate_config_file("defaults.toml"),
        schema_file: locate_config_file("schema.json"),
        library_db: PathBuf::from("PhairDJ").join("library.db"),
        cache_root: PathBuf::from("PhairDJ").join("cache"),
    };

    let mut state = bootstrap_with(&paths);
    state.warnings.push(format!(
        "The application directories could not be determined ({reason}). Relative paths are used."
    ));
    state
}
