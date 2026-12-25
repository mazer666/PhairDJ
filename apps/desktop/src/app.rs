// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app.rs — the state of the desktop shell and the logic behind it.
//!
//! The module holds three things:
//!
//!   * the state of the window ([AppState]),
//!   * the messages the panels send ([Message]) and the update function
//!     that answers them (in `app/update.rs`),
//!   * the start-up logic ([bootstrap]) that builds the state without a
//!     window, so it can be tested.
//!
//! Rules that hold here:
//!   - a broken user file, a missing database or a missing folder is
//!     reported, never fatal: the application starts in any case;
//!   - every number the user sees comes from the real library, never from
//!     a placeholder.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use iced::futures::channel::mpsc::UnboundedSender;
use iced::Task;
use phairdj_core::config::{Diagnostics, Settings};
use phairdj_core::TrackId;
use phairdj_library::{LibraryCacheStats, ManualCrate, ScanOptions, SmartCrate, Track};

use crate::dj::DjState;
use crate::midi::MidiHub;
use crate::model::SortKey;

mod analysis;
mod audio_devices;
mod auto_gain;
mod boot;
pub(crate) mod cache;
mod crossfader;
mod double_click;
mod drawer_state;
mod drop;
mod folder_picker;
mod hotkeys;
mod io;
mod keymap;
pub(crate) mod library_drag;
mod library_filter;
pub(crate) mod library_scroll;
mod library_selection;
mod manual_crates;
mod mcp;
mod message;
mod midi;
mod mixer_session;
mod panel;
mod paths;
mod phase_zoom;
mod quick_library;
mod report;
mod settings_apply;
pub(crate) mod settings_writer;
mod shortcuts;
mod smart_crates;
pub mod stems_model;
mod time_display;
mod typing;
mod update;

pub use analysis::PendingAnalysis;
pub use auto_gain::AutoGainChange;
pub use boot::{bootstrap, fallback_state};
#[cfg(test)]
pub use boot::{bootstrap_with, BootstrapPaths};
pub use double_click::DoubleClick;
pub use hotkeys::key_press_message;
#[cfg(test)]
pub use io::save_settings;
pub use io::{load_tracks, scan_music_folders};
pub use message::{Message, SavedSettings};
pub use midi::MidiMappingAction;
pub use midi::{pending_takeovers, PendingTakeover};
pub use panel::Panel;
pub use paths::locate_config_file;
pub use report::{diagnostic_report, status_summary, write_diagnostic_dump};
pub use shortcuts::{ShortcutConflict, ShortcutsFilter};
pub use stems_model::StemsModelUpdate;
pub use typing::id_of;
pub use typing::window_event_message as typing_window_event_message;
pub use typing::MouseGesture;
pub use typing::TextField;
pub use update::update;

/// How many tracks the shell loads into the list.
///
/// The library search has its own default limit; the shell asks for more
/// so that a big collection is not silently cut off.
const TRACK_LIST_LIMIT: u32 = 1000;

// ---------------------------------------------------------------------------
// Panels
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// The tracks read from the database together with the real row count.
#[derive(Debug, Clone)]
pub struct LoadedTracks {
    /// The tracks of the library.
    pub tracks: Vec<Track>,
    /// The number of rows in the tracks table.
    pub count: i64,
}

/// The state of the application window.
#[derive(Debug)]
pub struct AppState {
    /// The merged settings of the two configuration layers.
    pub settings: Settings,
    /// The file the settings are written to.
    pub settings_path: PathBuf,
    /// The shipped defaults file, when it was found.
    pub defaults_path: Option<PathBuf>,
    /// The schema file, when it was found.
    pub schema_path: Option<PathBuf>,
    /// Whether the settings matched the schema.
    pub schema_validated: bool,
    /// The resolved paths of the application.
    pub diagnostics: Diagnostics,
    /// The library database.
    pub library_path: PathBuf,
    /// Whether the database existed before the application started.
    pub database_present: bool,
    /// The music root the scanner reads.
    pub music_root: PathBuf,
    /// The music root as it is shown in the settings editor.
    pub music_root_input: String,
    /// Whether the music root exists.
    pub music_root_present: bool,
    /// The root of the stem and analysis cache.
    pub cache_root: PathBuf,
    /// The tracks of the library.
    pub tracks: Vec<Track>,
    /// The tracks after filtering and sorting.
    pub visible_tracks: Vec<Track>,
    /// The text of the search field.
    pub filter_text: String,
    /// Whether the list only shows the tracks that fit to the decks.
    ///
    /// The filter needs a key on one of the decks; without one it
    /// cannot decide which tracks fit.
    pub harmonic_filter: bool,
    /// Whether the list only shows the tracks that fit to the key of the
    /// deck that has the focus.
    ///
    /// The filter is the "match" of the studio: it narrows the list
    /// down to the tracks that fit to the key the DJ mixes with.  It
    /// needs a key on the focused deck; without one it cannot decide
    /// which tracks fit.
    pub focused_key_filter: bool,
    /// The column the list is sorted by.
    pub sort_key: SortKey,
    /// The smart crates of the library.
    ///
    /// The crates are read from the database; the interface only shows
    /// them and writes them back.
    pub smart_crates: Vec<SmartCrate>,
    /// The crate the list is filtered by.
    ///
    /// `None` stands for every track of the library.
    pub selected_smart_crate: Option<i64>,
    /// The manual crates of the library.
    ///
    /// The crates are read from the database; the interface only shows
    /// them and writes them back.
    pub manual_crates: Vec<ManualCrate>,
    /// The manual crate the list is filtered by.
    ///
    /// `None` stands for every track of the library.
    pub selected_manual_crate: Option<i64>,
    /// The name of the manual crate that is about to be written.
    pub manual_crate_name_input: String,
    /// The members of the manual crates that were read.
    ///
    /// The list of the window is filtered by these numbers; the tracks
    /// themselves stay in the library.  The membership is kept per crate,
    /// so that a crate the user returns to is filtered right away.
    pub manual_crate_members: HashMap<i64, HashSet<TrackId>>,
    /// The lower bound of the tempo, as the user typed it.
    pub bpm_min_input: String,
    /// The upper bound of the tempo, as the user typed it.
    pub bpm_max_input: String,
    /// The number of rows in the tracks table.
    pub track_count: i64,
    /// When the last scan finished, in unix milliseconds.
    pub last_scan_at_ms: Option<i64>,
    /// The summary of the last scan.
    pub last_scan_summary: Option<String>,
    /// The failures of the last scan.
    pub last_scan_failures: Vec<String>,
    /// The last error the application ran into.
    pub last_error: Option<String>,
    /// The messages that warn about a broken configuration.
    pub warnings: Vec<String>,
    /// The result of the last settings write.
    pub settings_notice: Option<String>,
    /// The number of the newest write of the settings the window took
    /// over.
    ///
    /// The number orders the answers of the writes: an answer that
    /// carries a smaller number than the one the window already holds
    /// is an old answer, and it is dropped instead of taking the window
    /// back to an older state (Wave 49).
    pub latest_saved_sequence: u64,
    /// The panel the window shows.
    pub panel: Panel,
    /// The panel the window showed before the reference of the
    /// shortcuts was opened.
    ///
    /// The reference is a panel on top of the work of the DJ: closing
    /// it brings the DJ back to the panel he was working in.
    pub panel_before_shortcuts: Panel,
    /// The keyboard map of the window.
    ///
    /// The map holds the bindings that are really in force — the copy
    /// of the user on top of the shipped map — and it is the source of
    /// the reference of the shortcuts.
    pub keymap: crate::app::keymap::Keymap,
    /// The text of the search field of the reference of the shortcuts.
    ///
    /// The search narrows the reference down to the bindings that fit
    /// to the text: the key combination, the name of the action or the
    /// intent string.
    pub shortcuts_search: String,
    /// The text field that has the keyboard of the DJ.
    ///
    /// The DJ types in the field, so the keys are his and not the
    /// studio's: the shortcuts of the studio wait until he leaves the
    /// field.  The value is `None` when no field has the keyboard.
    pub typing_field: Option<TextField>,
    /// The phase of the mouse gesture of the window.
    ///
    /// The gesture pairs the press of the mouse with the click it
    /// causes, so that the guard of the typing does not depend on the
    /// order in which the two messages arrive (see `app/typing.rs`).
    pub mouse_gesture: MouseGesture,
    /// The last click of the DJ on the row of a track.
    ///
    /// `iced` 0.13 has no widget that reports a double click: the
    /// window keeps the last click itself and recognises the double
    /// click (see `app/double_click.rs`).
    pub double_click: DoubleClick,
    /// The action that waits for a new key.
    ///
    /// The value is `None` when no binding waits to be rebound.
    pub shortcuts_rebind: Option<phairdj_core::config::keymap::Intent>,
    /// The filter of the summary bar of the reference.
    ///
    /// The filter narrows the reference down to the lines the DJ is
    /// looking for: the whole map, the actions that carry a change of
    /// the user, or the actions that have no key.
    pub shortcuts_filter: ShortcutsFilter,
    /// The key that waits for the decision of the DJ.
    ///
    /// The value is `None` when no key stands in the way of two
    /// actions.
    pub pending_shortcut_conflict: Option<ShortcutConflict>,
    /// The message of the last action on the key map of the user.
    pub shortcuts_notice: Option<String>,
    /// Whether a scan is running.
    pub busy: bool,
    /// The file the last diagnostic dump was written to.
    pub dump_path: Option<PathBuf>,
    /// The bridge of the agent.
    ///
    /// The bridge starts in the default-deny mode: no tool is reachable
    /// until the user grants an access (SEC-005 criterion 1).
    pub mcp: crate::mcp::McpBridge,
    /// The file the audit log of the agent was written into.
    pub mcp_audit_export: Option<PathBuf>,
    /// The track whose row is under the mouse.
    pub hovered_track: Option<TrackId>,
    /// The track the DJ has selected in the list of the library.
    ///
    /// The selection is the row that stands out; the arrow keys move it
    /// through the list and the enter key loads the track onto the deck
    /// that has the focus (see `app/library_selection.rs`).
    pub selected_track: Option<TrackId>,
    /// The place of the selected track in the list of the library.
    ///
    /// The value is the index of the selected track in the filtered
    /// list of the library.  A filter that hides the selected track
    /// moves the selection to the row that took its place: the place of
    /// the DJ in the list is kept, and the selection does not jump back
    /// to the first row (see `app/library_selection.rs`).
    pub selected_index: Option<usize>,
    /// The scroll of the table of the library panel.
    ///
    /// The scroll belongs to the window: the keyboard moves the
    /// selection through the list, and the list follows so that the
    /// selected row stays on the screen (see `app/library_scroll.rs`).
    pub library_scroll: library_scroll::ListScroll,
    /// The scroll of the quick library of the studio.
    pub quick_library_scroll: library_scroll::ListScroll,
    /// The DJ studio: two decks, the mixer and the audio engine.
    pub dj: DjState,
    /// The drawer that stands open on a deck.
    ///
    /// The value is `None` when no drawer of the deck stands open: a deck
    /// shows only what a DJ plays with, and the secondary tools are one
    /// click away.  The first entry belongs to deck A, the second to deck
    /// B.
    pub deck_drawer: [Option<crate::drawers::DeckDrawer>; 2],
    /// The drawer that stands open in the studio.
    ///
    /// The value is `None` when no drawer of the studio stands open: the
    /// sampler and the macros wait in their tab until the DJ asks for
    /// them.
    pub studio_drawer: Option<crate::drawers::StudioDrawer>,
    /// Whether the quick library of the studio stands expanded.
    ///
    /// The quick library stands compact at the bottom of the studio: the
    /// decks, the mixer and the library fit into the window without a
    /// scroll.  The DJ who wants to browse the crates and the tracks
    /// expands it; the studio grows with it and scrolls, and the decks
    /// stay at the top of the studio (see `panels/studio/quick_library.rs`).
    pub quick_library_expanded: bool,
    /// The tracks that wait for their analysis.
    pub analysis_queue: Vec<PendingAnalysis>,
    /// True while a track of the library is analysed.
    pub analysing: bool,
    /// The MIDI hub: the devices, the bindings and the takeover.
    pub midi: MidiHub,
    /// The output devices the system offers for the audio stream.
    ///
    /// The list comes from the audio engine; it is empty on a machine
    /// without an audio device.
    pub output_devices: Vec<String>,
    /// The deck a dragged file would land on.
    ///
    /// The value is the place of the deck in the studio: 0 = deck A,
    /// 1 is deck B.  It is set while a file the studio can load hovers
    /// over the window and cleared as soon as the file leaves the window
    /// or is dropped.
    pub drop_hover_deck: Option<usize>,
    /// The sender of the progress of the model download.
    ///
    /// The sender comes from the subscription of the window; it is
    /// `None` until the subscription is attached.
    pub stems_model_sender: Option<UnboundedSender<StemsModelUpdate>>,
    /// True while the separation model is being downloaded.
    pub stems_model_downloading: bool,
    /// The share of the model that has arrived.
    pub stems_model_progress: f32,
    /// The message of the last action about the separation model.
    pub stems_model_notice: Option<String>,
    /// The numbers of the cache of the library.
    ///
    /// The numbers are a snapshot: they are read again when the user
    /// asks for them.
    pub cache_stats: Option<LibraryCacheStats>,
    /// The size of the stem cache of the user, in bytes.
    pub stems_cache_bytes: u64,
    /// True while the user is asked whether the waveform cache may be
    /// cleared.
    ///
    /// The clear happens in two steps: the button asks first, and only
    /// the answer of the user removes the waveforms.
    pub cache_clear_confirmed: bool,
    /// True while the user is asked whether the stem cache may be
    /// cleared.
    ///
    /// The clear happens in two steps: the button asks first, and only
    /// the answer of the user removes the stems.
    pub stems_cache_clear_confirmed: bool,
    /// The message of the last action about the cache of the library.
    pub cache_notice: Option<String>,
    /// The message of the last cleanup of the orphan tracks: how many
    /// tracks left the library and how many stayed.
    pub cleanup_notice: Option<String>,
    /// The track of the library that is in the hand of the DJ (LIB-010).
    ///
    /// The track is dragged into a manual crate of the library.  The
    /// value is `None` when no drag runs.
    pub dragged_track: Option<TrackId>,
    /// The manual crate under the mouse while a track is dragged.
    ///
    /// The crate is the target of the drop; the mouse that is let go of
    /// over it puts the track into it.
    pub crate_drop_target: Option<i64>,
    /// The moment the controls of the mixer were changed the last time.
    ///
    /// The value is `None` when no fader of the mixer waits to be
    /// written.  The tick of the window writes the file of the user when
    /// the fader has rested (see `app::mixer_session`).
    pub mixer_session_dirty_at: Option<Instant>,
    /// The number of times the controls of the mixer were written into
    /// the settings file.
    ///
    /// The counter shows how often the file of the user was touched by
    /// the mixer: the wait of the faders keeps the number small.
    pub mixer_session_writes: u64,
}

impl AppState {
    /// Apply the search text and recompute the visible tracks.
    ///
    /// The answer is the task that scrolls the list of the library: a
    /// search that moved the selection of the DJ brings its row onto
    /// the screen.
    pub fn set_filter(&mut self, text: String) -> Option<Task<Message>> {
        self.filter_text = text;
        self.recompute_visible()
    }

    /// Change the sort column and recompute the visible tracks.
    ///
    /// The answer is the task that scrolls the list of the library: a
    /// new order can move the selection of the DJ to another row.
    pub fn set_sort(&mut self, key: SortKey) -> Option<Task<Message>> {
        self.sort_key = key;
        self.recompute_visible()
    }

    /// The crate the list is filtered by.
    ///
    /// `None` when every track is shown.
    pub fn selected_crate(&self) -> Option<&SmartCrate> {
        let selected = self.selected_smart_crate?;
        self.smart_crates.iter().find(|value| value.id == selected)
    }

    /// The manual crate the list is filtered by.
    ///
    /// `None` when every track is shown or when the crate was deleted
    /// in the meantime.
    pub fn selected_manual_crate(&self) -> Option<&ManualCrate> {
        let selected = self.selected_manual_crate?;
        self.manual_crates.iter().find(|value| value.id == selected)
    }

    /// Filter and sort the loaded tracks.
    ///
    /// The answer is the task that scrolls the list of the library: a
    /// list that moved the selection of the DJ brings its row onto the
    /// screen.  The answer is `None` when the selection did not move.
    pub fn recompute_visible(&mut self) -> Option<Task<Message>> {
        library_filter::recompute_visible(self)
    }

    /// The options the folder scan runs with.
    pub fn scan_options(&self) -> ScanOptions {
        ScanOptions {
            recursive: true,
            follow_symlinks: self.settings.library.follow_symlinks,
            ignore_globs: self.settings.library.ignore_files.clone(),
        }
    }

    /// The number of tracks of the library that are not finished yet.
    ///
    /// A track without a key is not finished either: the badge of the
    /// Camelot wheel and the harmonic filter need it.  A track without a
    /// loudness is not finished either: the auto gain needs it.
    pub fn pending_analysis_count(&self) -> usize {
        self.tracks
            .iter()
            .filter(|track| analysis::needs_analysis(track))
            .count()
    }

    /// The music folders of the library, without duplicates.
    ///
    /// The list is the music root of the settings and the folders the
    /// DJ added with the native dialog (Wave 51).  The paths are the
    /// ones of the settings, so that a folder can be taken out of the
    /// library again.
    pub fn music_folders(&self) -> Vec<PathBuf> {
        self.settings.library.all_music_roots()
    }

    /// The music root the scanner uses, resolved again after a change.
    pub fn resolve_music_root(&mut self) {
        self.music_root = self
            .settings
            .resolved_music_root()
            .unwrap_or_else(|_| PathBuf::from(self.settings.library.music_root.trim()));
        self.music_root_present = self.music_root.exists();
    }
}

impl Drop for AppState {
    /// Write the controls of the mixer that still wait, before the state
    /// goes away.
    ///
    /// A fader of the mixer waits for its window before the file of the
    /// user is written.  The application can end inside that window, and
    /// then the wait would take the change of the DJ with it: the file is
    /// written here, without waiting (MIXER-011).
    ///
    /// The write is the write of the "Save" button — the file is written as
    /// a whole and atomically — and it happens in the thread that ends the
    /// application, so it is finished before the process goes away.
    ///
    /// A change of the window that waits for its write is written as well:
    /// the file of the user carries the newest state of the session, and not
    /// only the controls of the mixer.
    ///
    /// A state that waits for nothing writes nothing.
    fn drop(&mut self) {
        if mixer_session::flush_if_dirty(self) {
            tracing::debug!("the controls of the mixer were written at the end of the session");
        }

        // A change that waits for its write is written as well, so that
        // the file of the user carries the newest state of the session
        // and not only the controls of the mixer.
        match settings_writer::flush(self) {
            Ok(true) => {
                tracing::debug!("the settings that waited were written at the end of the session")
            }
            Ok(false) => {}
            Err(error) => {
                tracing::error!(%error, "the settings that waited could not be written")
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

#[cfg(test)]
mod analysis_tests;
#[cfg(test)]
mod audio_devices_tests;
#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod crossfader_tests;
#[cfg(test)]
mod drawer_state_tests;
#[cfg(test)]
mod drop_tests;
#[cfg(test)]
mod folder_picker_tests;
#[cfg(test)]
mod hotkeys_tests;
#[cfg(test)]
mod keymap_tests;
#[cfg(test)]
mod library_drag_tests;
#[cfg(test)]
mod library_filter_tests;
#[cfg(test)]
mod library_navigation_tests;
#[cfg(test)]
mod library_scan_tests;
#[cfg(test)]
mod library_scroll_tests;
#[cfg(test)]
mod library_selection_tests;
#[cfg(test)]
mod manual_crates_tests;
#[cfg(test)]
mod meter_tests;
#[cfg(test)]
mod midi_tests;
#[cfg(test)]
mod mixer_session_tests;
#[cfg(test)]
mod music_folder_tests;
#[cfg(test)]
mod orphan_tests;
#[cfg(test)]
mod phase_zoom_tests;
#[cfg(test)]
mod quick_library_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod settings_writer_tests;
#[cfg(test)]
mod shortcuts_tests;
#[cfg(test)]
mod smart_crates_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod time_display_tests;
#[cfg(test)]
mod typing_tests;
