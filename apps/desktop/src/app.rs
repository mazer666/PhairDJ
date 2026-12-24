// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app.rs — the state of the desktop shell and the logic behind it.
//!
//! The module holds three things:
//!
//!   * the state of the window ([AppState]),
//!   * the messages the panels send ([Message]) and the update function
//!     that answers them,
//!   * the start-up logic ([bootstrap]) that builds the state without a
//!     window, so it can be tested.
//!
//! Rules that hold here:
//!   - a broken user file, a missing database or a missing folder is
//!     reported, never fatal: the application starts in any case;
//!   - every number the user sees comes from the real library, never from
//!     a placeholder.

use std::path::PathBuf;

use iced::futures::channel::mpsc::UnboundedSender;
use iced::Task;
use phairdj_core::config::{Diagnostics, Settings};
use phairdj_core::TrackId;
use phairdj_library::{ScanOptions, ScanReport, Track};

use crate::analysis::AnalysisOutcome;
use crate::dj::{DjMessage, DjState};
use crate::midi::{MidiCommand, MidiHub, MidiUpdate};
use crate::model::{self, SortKey};

mod analysis;
mod audio_devices;
mod auto_gain;
mod boot;
mod drop;
mod hotkeys;
mod io;
mod library_filter;
mod mcp;
mod midi;
mod panel;
mod paths;
mod report;
mod settings_apply;
pub mod stems_model;

pub use analysis::PendingAnalysis;
pub use auto_gain::AutoGainChange;
pub use boot::{bootstrap, fallback_state};
#[cfg(test)]
pub use boot::{bootstrap_with, BootstrapPaths};
#[cfg(test)]
pub use hotkeys::hotkey_for;
pub use hotkeys::{hotkey_from_key, hotkey_message, Hotkey};
pub use io::{load_tracks, save_settings, scan_music_folder};
pub use midi::MidiMappingAction;
pub use midi::{pending_takeovers, PendingTakeover};
pub use panel::Panel;
pub use paths::locate_config_file;
pub use report::{diagnostic_report, status_summary, write_diagnostic_dump};
pub use stems_model::StemsModelUpdate;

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

/// Everything the panels can tell the application.
#[derive(Debug, Clone)]
pub enum Message {
    /// Show another panel.
    SelectPanel(Panel),
    /// The search field changed.
    FilterChanged(String),
    /// The search field was cleared.
    ClearSearch,
    /// The harmonic filter was switched on or off.
    ToggleHarmonicFilter,
    /// The list is sorted by another column.
    SortBy(SortKey),
    /// Reload the track list from the database.
    ReloadLibrary,
    /// The track list was read.
    TracksLoaded(Result<LoadedTracks, String>),
    /// Scan the music folder.
    ScanMusicFolder,
    /// The scan finished.
    ScanFinished(Result<ScanReport, String>),
    /// The music root field changed.
    MusicRootChanged(String),
    /// The sample rate of the audio stream was chosen.
    ///
    /// The value takes effect when the settings are written: the audio
    /// streams are opened again with the new sample rate.
    AudioSampleRate(u32),
    /// The buffer size of the audio stream was chosen.
    ///
    /// The value takes effect when the settings are written: the audio
    /// streams are opened again with the new buffer size.
    AudioBufferSize(u32),
    /// A named latency preset was chosen.
    ///
    /// The preset carries the buffer size it stands for.
    AudioPresetSelected(crate::dj::AudioPreset),
    /// The output devices of the system were read again.
    RefreshOutputDevices,
    /// The output device of the audio stream was chosen.
    ///
    /// An empty name stands for the device of the system.  The value
    /// takes effect when the settings are written: the audio streams are
    /// opened again on the new device.
    OutputDeviceSelected(String),
    /// The device of the headphone cue was chosen.
    ///
    /// An empty name stands for the device of the system: the cue bus
    /// then plays through the main output.  The value takes effect when
    /// the settings are written.
    CueDeviceSelected(String),
    /// Open the audio streams again with the settings of the window.
    ///
    /// The action applies the audio settings without writing the
    /// settings file; it is useful when a device was plugged in while
    /// PhairDJ runs.
    ApplyAudioSettings,
    /// Write the settings to the user settings file.
    SaveSettings,
    /// The settings were written.
    ///
    /// The settings are boxed: they are much bigger than the other
    /// variants of the message.
    SettingsSaved(Result<Box<Settings>, String>),
    /// Write the diagnostic dump to a file.
    ExportDiagnosticDump,
    /// The diagnostic dump was written.
    DiagnosticDumpExported(Result<PathBuf, String>),
    /// The access the user granted to the agent.
    McpAccessSelected(crate::mcp::McpAccess),
    /// The auto gain of the settings panel changed.
    ///
    /// The change is boxed in the variant, so the message of the window
    /// stays small.
    AutoGainChanged(Box<AutoGainChange>),
    /// Write the audit log of the agent into a text file.
    ExportMcpAuditLog,
    /// The mouse entered the row of a track.
    HoverTrackEntered(TrackId),
    /// The mouse left the row of a track.
    HoverTrackLeft(TrackId),
    /// Analyse every track of the library that has no tempo yet.
    AnalysePending,
    /// The analysis of a track of the library finished.
    AnalysisFinished {
        /// The track that was analysed.
        track_id: TrackId,
        /// The file that was analysed.
        path: PathBuf,
        /// The result of the analysis.
        result: AnalysisOutcome,
    },
    /// The studio changed something.
    ///
    /// The messages of the studio are boxed in the variant, so the
    /// message of the window stays small.
    Dj(DjMessage),
    /// A shortcut of the studio was pressed.
    Hotkey(Hotkey),
    /// A command of the MIDI hub.
    Midi(MidiCommand),
    /// The mapping of the controller changed.
    ///
    /// The action is boxed, so that the message of the window stays
    /// small.
    MidiMapping(Box<MidiMappingAction>),
    /// The subscription channel of the MIDI events is ready.
    MidiChannelReady(UnboundedSender<MidiUpdate>),
    /// The MIDI worker reports something.
    MidiUpdate(MidiUpdate),
    /// The download of the separation model was asked for.
    ///
    /// The download is an explicit action of the user: it is about
    /// 290 MB and it never happens on its own (SEC-002).
    DownloadStemsModel,
    /// The subscription channel of the model download is ready.
    StemsModelChannelReady(UnboundedSender<StemsModelUpdate>),
    /// The download of the separation model reports something.
    StemsModelUpdate(StemsModelUpdate),
    /// The download of the separation model finished.
    ///
    /// The result carries the path of the model or the reason why the
    /// download failed.
    StemsModelDownloadFinished(Result<String, String>),
    /// A file was dropped onto the window.
    ///
    /// The path is the file the user dropped onto the window; the studio
    /// decides whether the file can be loaded and which deck takes it.
    FileDropped(PathBuf),
    /// A file hovers over the window.
    ///
    /// The path is the file that is dragged over the window.  The studio
    /// answers with the deck that would take the file, so the interface
    /// can show where the file lands.
    FileHovered(PathBuf),
    /// The dragged files left the window.
    FilesHoveredLeft,
}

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
    /// The column the list is sorted by.
    pub sort_key: SortKey,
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
    /// The panel the window shows.
    pub panel: Panel,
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
    /// The DJ studio: two decks, the mixer and the audio engine.
    pub dj: DjState,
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
}

impl AppState {
    /// Apply the search text and recompute the visible tracks.
    pub fn set_filter(&mut self, text: String) {
        self.filter_text = text;
        self.recompute_visible();
    }

    /// Change the sort column and recompute the visible tracks.
    pub fn set_sort(&mut self, key: SortKey) {
        self.sort_key = key;
        self.recompute_visible();
    }

    /// Filter and sort the loaded tracks.
    pub fn recompute_visible(&mut self) {
        library_filter::recompute_visible(self);
    }

    /// The options the folder scan runs with.
    pub fn scan_options(&self) -> ScanOptions {
        ScanOptions {
            recursive: true,
            follow_symlinks: self.settings.library.follow_symlinks,
            ignore_globs: self.settings.library.ignore_files.clone(),
        }
    }

    /// The number of tracks of the library that have no tempo or no key.
    ///
    /// A track without a key is not finished either: the badge of the
    /// Camelot wheel and the harmonic filter need it.
    pub fn pending_analysis_count(&self) -> usize {
        self.tracks
            .iter()
            .filter(|track| track.bpm.is_none() || track.key.is_none())
            .count()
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

// ---------------------------------------------------------------------------
// Update
// ---------------------------------------------------------------------------

/// Answer a message.
pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::SelectPanel(panel) => {
            state.panel = panel;
            Task::none()
        }
        Message::FilterChanged(text) => {
            state.set_filter(text);
            Task::none()
        }
        Message::ClearSearch => library_filter::clear_search(state),
        Message::ToggleHarmonicFilter => library_filter::toggle_harmonic_filter(state),
        Message::SortBy(key) => {
            state.set_sort(key);
            Task::none()
        }
        Message::ReloadLibrary => {
            let path = state.library_path.clone();
            Task::perform(async move { load_tracks(&path) }, Message::TracksLoaded)
        }
        Message::TracksLoaded(Ok(loaded)) => {
            state.tracks = loaded.tracks;
            state.track_count = loaded.count;
            state.recompute_visible();
            Task::none()
        }
        Message::TracksLoaded(Err(error)) => {
            state.last_error = Some(error);
            Task::none()
        }
        Message::ScanMusicFolder => {
            let root = state.music_root.clone();
            if !root.exists() {
                state.last_error = Some(format!(
                    "The music folder {} does not exist.",
                    root.display()
                ));
                return Task::none();
            }
            let options = state.scan_options();
            let path = state.library_path.clone();
            state.busy = true;
            Task::perform(
                async move { scan_music_folder(&path, &root, &options) },
                Message::ScanFinished,
            )
        }
        Message::ScanFinished(Ok(report)) => {
            state.busy = false;
            state.last_scan_at_ms = Some(model::now_unix_ms());
            state.last_scan_summary = Some(model::scan_summary(&report));
            state.last_scan_failures = model::scan_failure_lines(&report);
            state.last_error = if report.has_failures() {
                Some(format!(
                    "{} file(s) could not be imported.",
                    report.failed.len()
                ))
            } else {
                None
            };
            let path = state.library_path.clone();
            Task::perform(async move { load_tracks(&path) }, Message::TracksLoaded)
        }
        Message::ScanFinished(Err(error)) => {
            state.busy = false;
            state.last_error = Some(error);
            Task::none()
        }
        Message::MusicRootChanged(text) => {
            state.music_root_input = text;
            Task::none()
        }
        Message::AudioSampleRate(rate) => {
            state.settings.audio.sample_rate = rate;
            Task::none()
        }
        Message::AudioBufferSize(size) => {
            state.settings.audio.buffer_size = size;
            Task::none()
        }
        Message::AudioPresetSelected(preset) => {
            audio_devices::apply_latency_preset(state, preset);
            Task::none()
        }
        Message::RefreshOutputDevices => {
            audio_devices::refresh_output_devices(state);
            Task::none()
        }
        Message::OutputDeviceSelected(device) => {
            audio_devices::select_output_device(state, device);
            Task::none()
        }
        Message::CueDeviceSelected(device) => {
            audio_devices::select_cue_device(state, device);
            Task::none()
        }
        Message::SaveSettings => {
            let mut settings = state.settings.clone();
            settings.library.music_root = state.music_root_input.trim().to_string();
            let path = state.settings_path.clone();
            Task::perform(
                async move {
                    save_settings(&settings, &path)?;
                    Ok(Box::new(settings))
                },
                Message::SettingsSaved,
            )
        }
        Message::SettingsSaved(Ok(settings)) => {
            settings_apply::apply_saved_settings(state, *settings);
            Task::none()
        }
        Message::SettingsSaved(Err(error)) => {
            state.settings_notice = Some(format!("The settings were not saved: {error}"));
            state.last_error = Some(error);
            Task::none()
        }
        Message::ApplyAudioSettings => {
            settings_apply::apply_audio_settings(state);
            Task::none()
        }
        Message::ExportDiagnosticDump => {
            let report = diagnostic_report(state);
            let target = state.cache_root.join("diagnostics");
            Task::perform(
                async move { write_diagnostic_dump(&report, &target) },
                Message::DiagnosticDumpExported,
            )
        }
        Message::DiagnosticDumpExported(Ok(path)) => {
            state.dump_path = Some(path.clone());
            state.settings_notice = Some(format!(
                "The diagnostic report was written to {}.",
                path.display()
            ));
            state.last_error = None;
            Task::none()
        }
        Message::DiagnosticDumpExported(Err(error)) => {
            state.dump_path = None;
            state.settings_notice = Some(format!("The diagnostic report was not written: {error}"));
            state.last_error = Some(error);
            Task::none()
        }
        Message::HoverTrackEntered(track) => {
            state.hovered_track = Some(track);
            Task::none()
        }
        Message::AnalysePending => analysis::start_pending_analysis(state),
        Message::AnalysisFinished {
            track_id,
            path,
            result,
        } => analysis::finish_analysis(state, track_id, path, result),
        Message::Dj(message) => {
            // A change of the software arms the takeover of the control
            // it moved: the hardware has to reach the new value of the
            // software before it drives the parameter again.
            for target in crate::midi::takeover_targets_for(&message) {
                state.midi.arm(target);
            }

            // The studio owns its own logic; the window only carries the
            // message on.
            let outcome = match &message {
                DjMessage::AnalysisReady {
                    track_id,
                    result,
                    key,
                    ..
                } => Some((*track_id, result.clone(), key.clone())),
                _ => None,
            };

            let task = crate::dj::update(&mut state.dj, message).map(Message::Dj);

            // The agent bridge: the studio carries out the actions of
            // the agent itself, so the engine and the interface never
            // disagree.  The view of the studio is published for the
            // next call of an agent.
            let agent = state.mcp.apply_actions(&mut state.dj).map(Message::Dj);
            state.mcp.publish_view(&state.dj);

            // The tempo and the key of an analysed track belong into the
            // list, not only onto the deck.
            if let Some((track_id, result, key)) = outcome {
                analysis::apply_deck_analysis(state, track_id, result, key);
            }

            Task::batch([task, agent])
        }
        Message::Hotkey(hotkey) => {
            // A shortcut is only a shortcut of the studio; the window
            // forwards it and forgets about it.
            let message = hotkey_message(hotkey);

            crate::dj::update(&mut state.dj, message).map(Message::Dj)
        }
        Message::McpAccessSelected(access) => mcp::handle_access_selected(state, access),
        Message::AutoGainChanged(change) => {
            auto_gain::handle(state, *change);
            Task::none()
        }
        Message::ExportMcpAuditLog => mcp::handle_export_audit_log(state),
        Message::HoverTrackLeft(track) => {
            // The row is only cleared when it is still the hovered one:
            // moving up the list enters the next row before it leaves
            // the previous one.
            if state.hovered_track == Some(track) {
                state.hovered_track = None;
            }
            Task::none()
        }
        Message::Midi(command) => midi::handle_command(state, command),
        Message::MidiMapping(action) => midi::handle_mapping(state, *action),
        Message::MidiChannelReady(sender) => {
            state.midi.attach(sender);
            Task::none()
        }
        Message::MidiUpdate(update) => midi::handle_update(state, update),
        Message::DownloadStemsModel => {
            // The download starts only here, on an explicit action of
            // the user.  A separation never fetches the weights.
            state.stems_model_downloading = true;
            state.stems_model_progress = 0.0;
            state.stems_model_notice =
                Some("The separation model is being downloaded (about 290 MB).".to_string());
            stems_model::start_download(state)
        }
        Message::StemsModelChannelReady(sender) => {
            stems_model::attach_sender(state, sender);
            Task::none()
        }
        Message::StemsModelUpdate(update) => {
            match update {
                StemsModelUpdate::Progress(progress) => {
                    state.stems_model_progress = progress;
                }
            }
            Task::none()
        }
        Message::StemsModelDownloadFinished(outcome) => {
            state.stems_model_downloading = false;
            match outcome {
                Ok(path) => {
                    state.stems_model_progress = 1.0;
                    state.stems_model_notice = Some(format!(
                        "The separation model is ready and was checked ({path})."
                    ));
                }
                Err(reason) => {
                    state.stems_model_notice = Some(format!(
                        "The separation model could not be downloaded ({reason})."
                    ));
                }
            }
            Task::none()
        }
        Message::FileDropped(path) => drop::handle_drop(state, path),
        Message::FileHovered(path) => drop::handle_file_hovered(state, path),
        Message::FilesHoveredLeft => drop::handle_files_hovered_left(state),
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
mod drop_tests;
#[cfg(test)]
mod library_filter_tests;
#[cfg(test)]
mod midi_tests;
#[cfg(test)]
mod tests;
