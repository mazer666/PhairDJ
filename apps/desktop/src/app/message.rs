// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/message.rs — everything the panels can tell the application.
//!
//! The messages live in their own file, so that the state of the window
//! and the logic behind it stay readable: a message names what the user
//! did, and nothing else.

use std::path::PathBuf;

use iced::futures::channel::mpsc::UnboundedSender;
use phairdj_core::config::keymap::Intent;
use phairdj_core::config::Settings;
use phairdj_core::TrackId;
use phairdj_library::{ManualCrate, ScanReport, SmartCrate};

use crate::analysis::AnalysisOutcome;
use crate::app::library_scroll::{ListViewport, TrackList};
use crate::app::panel::Panel;
use crate::app::shortcuts::ShortcutsFilter;
use crate::app::stems_model::StemsModelUpdate;
use crate::app::{AutoGainChange, LoadedTracks, MidiMappingAction, TextField};
use crate::dj::DjMessage;
use crate::drawers::{DeckDrawer, StudioDrawer};
use crate::midi::{MidiCommand, MidiUpdate};
use crate::model::SortKey;

/// The settings that a write of the user carried.
///
/// The write carries the number of the moment it was asked for: the
/// window uses the number to know whether the answer is newer than the
/// state it already holds.  A write that answers late must not take
/// the window back to an older state and must not open the audio
/// streams again with older settings (Wave 49).
#[derive(Debug, Clone)]
pub struct SavedSettings {
    /// The number of the write that carried the settings.
    ///
    /// The number orders the writes of the settings file: a bigger
    /// number is a newer write.
    pub sequence: u64,
    /// The settings that were written.
    pub settings: Settings,
}

impl SavedSettings {
    /// The answer of a write of the settings file of the user.
    pub fn new(sequence: u64, settings: Settings) -> Self {
        Self { sequence, settings }
    }
}

/// Everything the panels can tell the application.
#[derive(Debug, Clone)]
pub enum Message {
    /// Show another panel.
    SelectPanel(Panel),
    /// The reference of the keyboard shortcuts was opened or closed.
    ///
    /// The message comes from the `KEYS` button of the header and from
    /// the shortcut `Ctrl+/`; both open the reference and close it
    /// again.
    ToggleShortcuts,
    /// The search field of the reference of the shortcuts changed.
    ///
    /// The message carries the text of the field; the reference shows
    /// the bindings that fit to it.
    ShortcutsSearchChanged(String),
    /// The search field of the reference of the shortcuts was cleared.
    ClearShortcutsSearch,
    /// The filter of the summary bar of the reference changed.
    ///
    /// The message carries the filter the DJ chose: every action, only
    /// the actions that carry a change of the user, or only the actions
    /// that have no key.
    ShortcutsFilterChanged(ShortcutsFilter),
    /// The two actions of a conflict exchange their keys.
    ///
    /// The action that wanted the key takes it, and the action that
    /// held it takes the key the first one had.
    ShortcutsConflictSwap,
    /// The action that holds the key loses it.
    ///
    /// The key the DJ pressed becomes the key of the action he
    /// rebinds; the action that held the key has no key any more.
    ShortcutsConflictTake,
    /// The conflict of a key was called off.
    ///
    /// The key map stays as it was: neither of the two actions changed.
    ShortcutsConflictCancel,
    /// A binding of the reference waits for a new key.
    ///
    /// The message carries the action the DJ rebinds; the next key
    /// press becomes its binding.
    ShortcutsRebindRequested(Intent),
    /// The rebinding of a binding was cancelled.
    ShortcutsRebindCancelled,
    /// One action of the reference goes back to the shipped binding.
    ///
    /// The message carries the action the DJ reverts; the binding the
    /// application ships with comes back and the change of the user is
    /// released.
    RevertShortcut(Intent),
    /// The bindings of the user were released.
    ///
    /// The bindings the application ships with come back.
    ResetShortcuts,
    /// The search field changed.
    FilterChanged(String),
    /// The search field was cleared.
    ClearSearch,
    /// The harmonic filter was switched on or off.
    ToggleHarmonicFilter,
    /// The filter by the key of the focused deck was switched on or off.
    ///
    /// The filter is the "match" of the studio: it shows the tracks
    /// that fit to the key of the deck the DJ works with.
    ToggleFocusedKeyFilter,
    /// A smart crate was chosen.
    ///
    /// `None` stands for every track of the library.
    SelectSmartCrate(Option<i64>),
    /// Every crate filter was taken away.
    ///
    /// The message stands for the entry **All Tracks** of the quick
    /// library: it takes the smart crate and the manual crate away at
    /// the same time, so the table shows every track of the library.
    SelectAllTracks,
    /// The current filters were saved as a new smart crate.
    SaveSmartCrate,
    /// A smart crate was deleted.
    DeleteSmartCrate(i64),
    /// The crates of the library were read again.
    ///
    /// The list of the crates is the answer of a write: a crate that was
    /// saved or deleted is read back from the database.
    SmartCratesLoaded(Result<Vec<SmartCrate>, String>),
    /// The lower bound of the tempo changed.
    BpmMinChanged(String),
    /// The upper bound of the tempo changed.
    BpmMaxChanged(String),
    /// The name of the manual crate that is about to be written changed.
    ManualCrateNameChanged(String),
    /// A manual crate was written with the name of the field.
    CreateManualCrate,
    /// A manual crate was chosen.
    ///
    /// `None` stands for every track of the library.
    SelectManualCrate(Option<i64>),
    /// A manual crate was deleted.
    DeleteManualCrate(i64),
    /// A track was added to a manual crate.
    AddTrackToManualCrate(TrackId),
    /// A track was removed from a manual crate.
    RemoveTrackFromManualCrate(TrackId),
    /// A manual crate was written and the crates were read again.
    ///
    /// The write of a crate is answered with the list of the crates, so
    /// that the chip of the new crate appears with the name it has in
    /// the database.
    ManualCrateCreated(Result<Vec<ManualCrate>, String>),
    /// The manual crates of the library were read again.
    ManualCratesLoaded(Result<Vec<ManualCrate>, String>),
    /// The members of a manual crate were read again.
    ///
    /// The answer carries the number of the crate, so that the members
    /// of two crates can never be mixed up.
    ManualCrateMembersLoaded(Result<(i64, Vec<TrackId>), String>),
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
    /// The DJ wants to pick a music folder.
    ///
    /// The dialog of the system stands open and waits for the answer of
    /// the DJ (Wave 51).
    ChooseMusicFolder,
    /// The dialog of the system answered.
    ///
    /// The answer carries the folder that was chosen, or nothing when
    /// the DJ closed the dialog.  A dialog that failed carries the
    /// reason of the failure.
    MusicFolderChosen(Result<Option<PathBuf>, String>),
    /// The DJ takes a music folder out of the library.
    ///
    /// The tracks of the folder stay in the library; only the folder is
    /// taken out of the list of the folders that are scanned.
    RemoveMusicFolder(PathBuf),
    /// The DJ wants to remove the tracks that no music folder covers.
    ///
    /// The cleanup removes the orphans of the library: the tracks that
    /// live in a folder the DJ took out of the library.  The tracks
    /// that a deck plays stay in the library.
    CleanOrphanTracks,
    /// The cleanup of the orphan tracks finished.
    ///
    /// The answer carries the report of the cleanup: the tracks that
    /// left the library and the tracks that stayed.
    OrphanTracksCleaned(Result<phairdj_library::RemovalReport, String>),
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
    /// The floor of the scale of the level meter was chosen, in dBFS.
    ///
    /// The value takes effect at once: the studio takes the new floor
    /// of the scale over without a restart.
    MeterFloorSelected(f32),
    /// The threshold of the limiter was chosen, in dBFS.
    ///
    /// The value takes effect at once: the studio takes the new
    /// threshold over without a restart.
    LimiterThresholdSelected(f32),
    /// The time the peak hold keeps a peak was chosen, in seconds.
    ///
    /// The value takes effect at once: the studio takes the new time of
    /// the peak hold over without a restart.
    PeakHoldSelected(f32),
    /// The time a clip stays visible was chosen, in seconds.
    ///
    /// The value takes effect at once: the studio takes the new time of
    /// the clip latch over without a restart.
    ClipLatchSelected(f32),
    /// The length of the ramp of the vinyl brake was chosen, in
    /// milliseconds.
    ///
    /// The value takes effect at once: the studio takes the new length
    /// of the ramp over without a restart.
    VinylBrakeDurationSelected(u32),
    /// A range of the jog bend was chosen in the settings panel.
    ///
    /// The value takes effect at once: the studio takes the new range
    /// over, so that the next bend of a deck uses it without a restart.
    JogBendPresetSelected(phairdj_core::config::JogBendPreset),
    /// Write the settings to the user settings file.
    SaveSettings,
    /// The settings were written.
    ///
    /// The settings are boxed: they are much bigger than the other
    /// variants of the message.  The answer carries the number of the
    /// write, so that a write that answers late can be recognised as
    /// an old one and dropped.
    SettingsSaved(Result<Box<SavedSettings>, String>),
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
    /// Read the numbers of the cache of the library again.
    RefreshCacheStats,
    /// The user asked to clear the waveform cache.
    ///
    /// The message only asks; the panel shows the warning and waits for
    /// the answer of the user.
    RequestClearWaveformCache,
    /// The user keeps the waveform cache.
    CancelClearWaveformCache,
    /// The user confirmed that the waveform cache may be cleared.
    ConfirmClearWaveformCache,
    /// The user asked to clear the stem cache.
    ///
    /// The message only asks; the panel shows the warning and waits for
    /// the answer of the user.
    RequestClearStemCache,
    /// The user keeps the stem cache.
    CancelClearStemCache,
    /// The user confirmed that the stem cache may be cleared.
    ConfirmClearStemCache,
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
    ///
    /// The message carries the intent the key stands for; the map
    /// that binds the key lives in `config/keymap.toml`.
    Hotkey(Intent),
    /// A key of the keyboard was pressed.
    ///
    /// The window decides what the key means: a binding that waits for
    /// a new key takes it first, a search field that has the keyboard
    /// keeps it, and the map of the window answers the rest.
    KeyPressed(iced::keyboard::Key, iced::keyboard::Modifiers),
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
    /// The user wants to hear a track of the library (LIB-010).
    ///
    /// The message carries the file of the track: the engine previews it
    /// on the cue bus.  The button of the track that is previewed stops
    /// the preview again.
    PreviewTrack {
        /// The track that is previewed.
        track_id: TrackId,
        /// The file of the track.
        path: PathBuf,
    },
    /// The user took a track of the library in his hand (LIB-010).
    ///
    /// The manual crates of the library become the targets of the drag.
    DragTrackStarted(TrackId),
    /// The mouse button was let go of (LIB-010).
    ///
    /// The track in the hand goes into the crate under the mouse; a
    /// mouse button that is let go of anywhere else cancels the drag.
    DragTrackReleased,
    /// The mouse entered a manual crate while a track is dragged.
    CrateDropTargetEntered(i64),
    /// The mouse left a manual crate.
    CrateDropTargetLeft(i64),
    /// The window of the studio was closed.
    ///
    /// The message carries the end of the session: the controls of the
    /// mixer that still wait are written right away, so the mixer the DJ
    /// left is the mixer the next start begins with (MIXER-011).
    ///
    /// The write of the end of the session is a fallback as well: the
    /// state of the window writes the same file when it goes away
    /// (see `impl Drop for AppState`).
    WindowClosed,
    /// A drawer of a deck was opened or closed.
    ///
    /// The deck is the place of the deck in the studio: 0 = deck A,
    /// 1 = deck B.  The drawer opens when it stands closed and closes
    /// when it is the drawer that already stands open.
    ToggleDeckDrawer {
        /// The place of the deck in the studio.
        deck: usize,
        /// The drawer the DJ clicked.
        drawer: DeckDrawer,
    },
    /// A drawer of the studio was opened or closed.
    ///
    /// The drawer opens when it stands closed and closes when it is the
    /// drawer that already stands open.
    ToggleStudioDrawer(StudioDrawer),
    /// The quick library of the studio was expanded or compacted.
    ///
    /// The quick library stands compact at the bottom of the studio: the
    /// decks, the mixer and the library fit into the window of 840
    /// pixels without a scroll.  The pill of the head of the library
    /// expands it for a DJ who wants to browse the crates and the
    /// tracks; the studio grows with it and scrolls, and the decks stay
    /// at the top of the studio.
    ToggleQuickLibraryExpanded,
    /// The mouse button was pressed.
    ///
    /// The message says that the DJ does something else than typing:
    /// the keyboard belongs to the studio again.
    MousePressed,
    /// The mouse button was let go of.
    ///
    /// The message ends the gesture of the mouse: the window knows
    /// that the DJ is done with the button (see `app/typing.rs`).
    MouseReleased,
    /// The DJ clicked on the row of a track.
    ///
    /// The message carries the track of the row.  A single click does
    /// nothing; a double click loads the track onto the deck that has
    /// the focus.
    TrackRowClicked(TrackId),
    /// The DJ clicked into a text field.
    ///
    /// The message names the field the DJ clicked into: the field takes
    /// the keyboard of the DJ from the click on, not only from the
    /// first character on (see `app/typing.rs`).
    TextFieldClicked(TextField),
    /// A list of tracks reported its measurements.
    ///
    /// The message carries the list and the size of the area that shows
    /// the rows and of the content behind them.  The shell needs both
    /// to know where a list has to scroll to when the keyboard moves
    /// the selection (see `app/library_scroll.rs`).
    TrackListViewport(TrackList, ListViewport),
}
