// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/update/library.rs — the answers to the messages of the library.
//!
//! The module carries the filters of the list, the crates (the smart
//! ones of the library and the manual ones of the user), the scan of
//! the music folder and the drag of a track into a crate.
//!
//! The search field of the list is a text field of the DJ: the
//! keyboard belongs to him while he types, and the shortcuts of the
//! studio wait (see `app/typing.rs`).

use std::time::Instant;

use iced::Task;

use crate::app::{
    library_drag, library_filter, library_selection, manual_crates, smart_crates, typing, AppState,
    Message,
};
use crate::dj::{DjMessage, DECK_A, DECK_B};
use crate::model::SortKey;

/// The search field of the list changed.
///
/// The keyboard belongs to the field from the first character of the
/// DJ: the shortcuts of the studio wait until he leaves the field.
///
/// The answer carries the task that scrolls the list: a search that
/// moved the selection of the DJ brings its row onto the screen.
pub fn set_filter(state: &mut AppState, text: String) -> Task<Message> {
    let field = typing::search_field(state.panel);
    let scrolled = state.set_filter(text).unwrap_or_else(Task::none);
    typing::begin(state, field);
    scrolled
}

/// The search field was cleared.
pub fn clear_search(state: &mut AppState) -> Task<Message> {
    typing::end(state);
    library_filter::clear_search(state)
}

/// The harmonic filter was switched on or off.
pub fn toggle_harmonic_filter(state: &mut AppState) -> Task<Message> {
    library_filter::toggle_harmonic_filter(state)
}

/// The filter by the key of the focused deck was switched on or off.
pub fn toggle_focused_key_filter(state: &mut AppState) -> Task<Message> {
    library_filter::toggle_focused_key_filter(state)
}

/// A smart crate was chosen.
pub fn select_smart_crate(state: &mut AppState, id: Option<i64>) -> Task<Message> {
    smart_crates::select(state, id)
}

/// Every crate filter was taken away.
pub fn select_all_tracks(state: &mut AppState) -> Task<Message> {
    library_filter::select_all_tracks(state)
}

/// The current filters were saved as a new smart crate.
pub fn save_smart_crate(state: &mut AppState) -> Task<Message> {
    smart_crates::save(state)
}

/// A smart crate was deleted.
pub fn delete_smart_crate(state: &mut AppState, id: i64) -> Task<Message> {
    smart_crates::delete(state, id)
}

/// The crates of the library were read again.
pub fn take_smart_crates(
    state: &mut AppState,
    crates: Vec<phairdj_library::SmartCrate>,
) -> Task<Message> {
    smart_crates::take_crates(state, crates)
}

/// The lower bound of the tempo changed.
pub fn set_bpm_min(state: &mut AppState, text: String) -> Task<Message> {
    let scrolled = smart_crates::set_bpm_min(state, text);
    typing::begin(state, typing::TextField::BpmMin);
    scrolled
}

/// The upper bound of the tempo changed.
pub fn set_bpm_max(state: &mut AppState, text: String) -> Task<Message> {
    let scrolled = smart_crates::set_bpm_max(state, text);
    typing::begin(state, typing::TextField::BpmMax);
    scrolled
}

/// The name of the manual crate that is about to be written changed.
pub fn set_manual_crate_name(state: &mut AppState, text: String) -> Task<Message> {
    manual_crates::set_name(state, text);
    typing::begin(state, typing::TextField::ManualCrateName);
    Task::none()
}

/// A manual crate was written with the name of the field.
///
/// The field is sent: the keyboard belongs to the studio again.
pub fn create_manual_crate(state: &mut AppState) -> Task<Message> {
    typing::end(state);
    manual_crates::create(state)
}

/// A manual crate was chosen.
pub fn select_manual_crate(state: &mut AppState, id: Option<i64>) -> Task<Message> {
    manual_crates::select(state, id)
}

/// A manual crate was deleted.
pub fn delete_manual_crate(state: &mut AppState, id: i64) -> Task<Message> {
    manual_crates::delete(state, id)
}

/// A track was added to a manual crate.
pub fn add_track(state: &mut AppState, track_id: phairdj_core::TrackId) -> Task<Message> {
    manual_crates::add_track(state, track_id)
}

/// A track was removed from a manual crate.
pub fn remove_track(state: &mut AppState, track_id: phairdj_core::TrackId) -> Task<Message> {
    manual_crates::remove_track(state, track_id)
}

/// A manual crate was written and the crates were read again.
pub fn take_created_crates(
    state: &mut AppState,
    crates: Vec<phairdj_library::ManualCrate>,
) -> Task<Message> {
    manual_crates::take_created_crates(state, crates)
}

/// The manual crates of the library were read again.
pub fn take_manual_crates(
    state: &mut AppState,
    crates: Vec<phairdj_library::ManualCrate>,
) -> Task<Message> {
    manual_crates::take_crates(state, crates)
}

/// The members of a manual crate were read again.
pub fn take_crate_members(
    state: &mut AppState,
    crate_id: i64,
    members: Vec<phairdj_core::TrackId>,
) -> Task<Message> {
    manual_crates::take_members(state, crate_id, members)
}

/// The list was sorted by another column.
///
/// The answer carries the task that scrolls the list: a new order can
/// move the selection of the DJ to another row.
pub fn set_sort(state: &mut AppState, key: SortKey) -> Task<Message> {
    state.set_sort(key).unwrap_or_else(Task::none)
}

/// The track list was read.
///
/// The answer carries the task that scrolls the list: a library that
/// changed can move the selection of the DJ to another row.
pub fn take_tracks(state: &mut AppState, loaded: crate::app::LoadedTracks) -> Task<Message> {
    state.tracks = loaded.tracks;
    state.track_count = loaded.count;
    state.recompute_visible().unwrap_or_else(Task::none)
}

/// The music folders were scanned.
///
/// Every folder of the library is scanned: the music root and the
/// folders the DJ added with the native dialog (Wave 51).
pub fn scan_music_folder(state: &mut AppState) -> Task<Message> {
    let roots = state
        .settings
        .resolved_music_roots()
        .unwrap_or_else(|_| state.music_folders());

    if roots.is_empty() {
        state.last_error = Some("No music folder is configured.".to_string());
        return Task::none();
    }

    let options = state.scan_options();
    let path = state.library_path.clone();
    state.busy = true;
    Task::perform(
        async move { crate::app::scan_music_folders(&path, &roots, &options) },
        Message::ScanFinished,
    )
}

/// The DJ wants to pick a music folder.
///
/// The dialog of the system stands open and waits for the answer of the
/// DJ; the window stays alive while it is open.
pub fn choose_music_folder(state: &mut AppState) -> Task<Message> {
    let _ = state;
    crate::app::folder_picker::choose_music_folder()
}

/// The dialog of the system answered.
///
/// A folder that was chosen joins the library: the folder is written
/// into the file of the user and the library is scanned right away, so
/// that the DJ sees his tracks without a second click.
pub fn music_folder_chosen(
    state: &mut AppState,
    answer: Result<Option<std::path::PathBuf>, String>,
) -> Task<Message> {
    match answer {
        Ok(Some(path)) => add_music_folder(state, path),
        Ok(None) => {
            // The DJ closed the dialog: that is his choice, not a
            // failure of the application.
            state.last_error = None;
            Task::none()
        }
        Err(error) => {
            state.last_error = Some(error);
            Task::none()
        }
    }
}

/// Add a music folder to the library.
///
/// The folder joins the list of the other folders; it becomes the
/// music root when the DJ has no root yet.  A folder that is already
/// part of the library is not added a second time.
fn add_music_folder(state: &mut AppState, path: std::path::PathBuf) -> Task<Message> {
    // The field of the settings shows the root of the library; the
    // folder the DJ picked joins the folders of the library.
    state.settings.library.music_root = state.music_root_input.trim().to_string();

    if !state.settings.library.add_music_root(&path) {
        state.last_error = Some(format!(
            "The folder {} is already part of the library.",
            path.display()
        ));
        return Task::none();
    }

    state.music_root_input = state.settings.library.music_root.trim().to_string();
    state.resolve_music_root();
    state.last_error = None;

    // The file of the user keeps the new folder, and the library is
    // scanned right away: the DJ sees his tracks.
    Task::batch([
        crate::app::settings_writer::persist(state),
        scan_music_folder(state),
    ])
}

/// A music folder is taken out of the library.
///
/// The tracks of the folder stay in the database of the user; only the
/// folder is taken out of the list of the folders that are scanned.
/// The DJ can remove the tracks that the folder left behind with the
/// cleanup of the orphan tracks.
pub fn remove_music_folder(state: &mut AppState, path: std::path::PathBuf) -> Task<Message> {
    if !state.settings.library.remove_music_root(&path) {
        return Task::none();
    }

    state.music_root_input = state.settings.library.music_root.trim().to_string();
    state.resolve_music_root();
    state.last_error = None;

    crate::app::settings_writer::persist(state)
}

/// The DJ wants to remove the tracks that no music folder covers.
///
/// The cleanup runs in a thread of its own: it opens the database of
/// the user and reads every row of it, and the window keeps painting
/// while it runs.
pub fn clean_orphan_tracks(state: &mut AppState) -> Task<Message> {
    let roots = cleanup_roots(state);
    let protected = protected_tracks(state);
    let path = state.library_path.clone();

    if roots.is_empty() {
        state.last_error = Some("The library has no music folder.".to_string());
        return Task::none();
    }

    state.busy = true;
    Task::perform(
        async move { crate::app::io::clean_orphan_tracks(&path, &roots, &protected) },
        Message::OrphanTracksCleaned,
    )
}

/// The cleanup of the orphan tracks finished.
///
/// The list of the library is read again: the tracks that left the
/// library must not stand in the list any more.
pub fn orphan_tracks_cleaned(
    state: &mut AppState,
    report: phairdj_library::RemovalReport,
) -> Task<Message> {
    state.busy = false;
    state.last_error = None;
    state.cleanup_notice = Some(cleanup_notice(&report));

    let path = state.library_path.clone();
    Task::perform(
        async move { crate::app::load_tracks(&path) },
        Message::TracksLoaded,
    )
}

/// The folders the cleanup compares the tracks of the library with.
///
/// The folders are the ones of the settings, with the home directory
/// expanded: the paths of the tracks in the database are absolute.
pub(crate) fn cleanup_roots(state: &AppState) -> Vec<std::path::PathBuf> {
    state
        .settings
        .resolved_music_roots()
        .unwrap_or_else(|_| state.music_folders())
}

/// The tracks that a deck plays — and the track the preview plays.
///
/// They stay in the library: the set of the DJ is never broken while it
/// plays.
pub(crate) fn protected_tracks(state: &AppState) -> Vec<phairdj_core::TrackId> {
    let mut protected: Vec<phairdj_core::TrackId> = state
        .dj
        .decks()
        .iter()
        .filter_map(|deck| deck.track_id)
        .collect();

    if let Some(preview) = state.dj.previewing_track() {
        protected.push(preview);
    }

    protected
}

/// The sentence that tells the DJ what the cleanup did.
fn cleanup_notice(report: &phairdj_library::RemovalReport) -> String {
    let mut notice = format!(
        "{} orphan track(s) removed from the library.",
        report.removed_count()
    );

    if !report.kept_on_deck.is_empty() {
        notice.push_str(&format!(
            " {} track(s) stayed, because a deck plays them.",
            report.kept_on_deck.len()
        ));
    }

    if !report.kept_covered.is_empty() {
        notice.push_str(&format!(
            " {} track(s) stayed, because another folder covers them.",
            report.kept_covered.len()
        ));
    }

    notice
}

/// The scan finished.
///
/// The track list is read again: the scan has brought new tracks into
/// the library.
pub fn scan_finished(state: &mut AppState, report: phairdj_library::ScanReport) -> Task<Message> {
    state.busy = false;
    state.last_scan_at_ms = Some(crate::model::now_unix_ms());
    state.last_scan_summary = Some(crate::model::scan_summary(&report));
    state.last_scan_failures = crate::model::scan_failure_lines(&report);
    state.last_error = if report.has_failures() {
        Some(format!(
            "{} file(s) could not be imported.",
            report.failed.len()
        ))
    } else {
        None
    };

    let path = state.library_path.clone();
    Task::perform(
        async move { crate::app::load_tracks(&path) },
        Message::TracksLoaded,
    )
}

/// The track list is read again.
pub fn reload_library(state: &mut AppState) -> Task<Message> {
    let path = state.library_path.clone();
    let crates_path = path.clone();
    let manual_path = path.clone();
    Task::batch([
        Task::perform(
            async move { crate::app::load_tracks(&path) },
            Message::TracksLoaded,
        ),
        // The crates are read again: a library that was created by the
        // scan carries the shipped crates from now on.
        Task::perform(
            async move { crate::app::io::load_smart_crates(&crates_path) },
            Message::SmartCratesLoaded,
        ),
        // The manual crates belong to the user and are read from the
        // same database.
        Task::perform(
            async move { crate::app::io::load_manual_crates(&manual_path) },
            Message::ManualCratesLoaded,
        ),
    ])
}

/// The DJ wants to hear a track of the library.
pub fn preview_track(
    state: &mut AppState,
    track_id: phairdj_core::TrackId,
    path: std::path::PathBuf,
) {
    // The studio owns the preview: the button starts it, and the
    // button of the track that runs stops it again.
    state.dj.toggle_preview(track_id, path);
}

/// The DJ clicked on the row of a track.
///
/// A single click selects the track: the row stands out, and the arrow
/// keys and the enter key work from there.  The buttons of the row
/// (preview, deck A, deck B, crate) stay the way they are.  A double
/// click loads the track onto the deck that has the focus — the way
/// djay Pro does it.
pub fn track_row_clicked(state: &mut AppState, track_id: phairdj_core::TrackId) -> Task<Message> {
    let window = phairdj_core::config::double_click_window(state.settings.ui.double_click_ms());
    let is_double_click = state
        .double_click
        .register(track_id, Instant::now(), window);

    library_selection::select(state, track_id);

    if !is_double_click {
        return Task::none();
    }

    load_onto_the_focused_deck(state, track_id)
}

/// Load a track of the library onto the deck that has the focus.
///
/// The deck that has the focus is the deck the DJ works with: the
/// track lands where he expects it.
pub(crate) fn load_onto_the_focused_deck(
    state: &mut AppState,
    track_id: phairdj_core::TrackId,
) -> Task<Message> {
    let Some(track) = state.tracks.iter().find(|track| track.id == track_id) else {
        return Task::none();
    };

    let loaded = crate::model::loaded_track(track);
    let deck = if state.dj.focused_deck() == 1 {
        DECK_B
    } else {
        DECK_A
    };

    super::studio::handle_dj(
        state,
        DjMessage::LoadTrack {
            deck,
            track: loaded,
        },
    )
}

/// The mouse entered the row of a track.
pub fn hover_track_entered(state: &mut AppState, track_id: phairdj_core::TrackId) {
    state.hovered_track = Some(track_id);
}

/// The mouse left the row of a track.
pub fn hover_track_left(state: &mut AppState, track_id: phairdj_core::TrackId) {
    // The row is only cleared when it is still the hovered one: moving
    // up the list enters the next row before it leaves the previous
    // one.
    if state.hovered_track == Some(track_id) {
        state.hovered_track = None;
    }
}

/// The DJ took a track of the library in his hand.
pub fn drag_track_started(state: &mut AppState, track_id: phairdj_core::TrackId) {
    library_drag::start(state, track_id);
}

/// The mouse button was let go of.
pub fn drag_track_released(state: &mut AppState) -> Option<(phairdj_core::TrackId, i64)> {
    library_drag::release(state)
}

/// A manual crate is under the mouse while a track is dragged.
pub fn crate_drop_target_entered(state: &mut AppState, crate_id: i64) {
    library_drag::enter_crate(state, crate_id);
}

/// The manual crate is not under the mouse any more.
pub fn crate_drop_target_left(state: &mut AppState, crate_id: i64) {
    library_drag::leave_crate(state, crate_id);
}
