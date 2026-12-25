// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! app/settings_writer.rs — the one writer of the settings file.
//!
//! Every write of the settings file of the user goes through this
//! module.  Two promises are kept here:
//!
//!   * **The snapshot is complete.**  The settings of the window are
//!     built in one place ([`snapshot`]), and they carry every value of
//!     the live session: the controls of the mixer, the drawers, the
//!     quick library, the mode of the time readout, the zoom of the
//!     phase strip and the curve of the crossfader, together with the
//!     settings of the panels (audio, stems, platter, library).  A
//!     write therefore never drops a change that waits for its write.
//!   * **The writes are ordered.**  The file of the user is written by
//!     one writer at a time, and every write carries the number of the
//!     moment it was asked for.  A write that a newer write has already
//!     replaced is dropped instead of overwriting the newer state.
//!
//! The write itself is the write of the core: the file is written as a
//! whole into a temporary file and renamed afterwards, with the
//! permissions SEC-004 demands (see
//! `phairdj_core::config::Settings::save_to`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use iced::Task;

use phairdj_core::config::{DeckDrawerState, MixerSettings, Settings, StudioDrawerState};

use crate::dj::config_curve;
use crate::drawers::{DeckDrawer, StudioDrawer};

use super::{AppState, Message, SavedSettings};

// ---------------------------------------------------------------------------
// The snapshot of the window
// ---------------------------------------------------------------------------

/// The settings of the window with every value of the live session.
///
/// The snapshot is the one place where the state of the session becomes
/// a setting of the user:
///
///   * the mixer: the studio owns the controls of the mixer, so the
///     controls are read from the studio and not from the settings of
///     the window;
///   * the window: the drawers of the decks and of the studio, the
///     quick library, the mode of the time readout and the zoom of the
///     phase strip are the state of the session;
///   * the mixer of the crossfader: the curve belongs to the studio,
///     which is the place where the DJ chooses it;
///   * the library: the music root the DJ typed is the one that is
///     written.
///
/// Every other setting (the audio devices, the level meter, the
/// platter, the auto gain, the stems and the library) is carried by
/// the settings of the window, which the panels write into.
pub fn snapshot(state: &AppState) -> Settings {
    merge(state, state.settings.clone())
}

/// The settings of the file with the values of the live session.
///
/// The live session owns a part of the settings: the controls of the
/// mixer, the drawers, the quick library, the mode of the time readout,
/// the zoom of the phase strip and the curve of the crossfader.  These
/// values are the state of the session, and they are newer than the
/// file: a write that was asked for earlier must not carry an old
/// fader or an old drawer back into the window.
///
/// The settings of the panels (the audio devices, the level meter, the
/// platter, the auto gain, the stems and the library) are the ones of
/// the file: the panel is the place where the user chooses them.
pub fn merge(state: &AppState, mut settings: Settings) -> Settings {
    // The library: the music root of the window is the one that is
    // written.
    settings.library.music_root = state.music_root_input.trim().to_string();

    // The mixer: the controls of the studio.
    settings.mixer = mixer_settings(state);

    // The window: the drawers of the decks and of the studio.
    settings.ui.deck_a_drawer = deck_drawer_state(state.deck_drawer[0]);
    settings.ui.deck_b_drawer = deck_drawer_state(state.deck_drawer[1]);
    settings.ui.studio_drawer = studio_drawer_state(state.studio_drawer);

    // The window: the quick library, the readout of the time and the
    // zoom of the phase strip.
    settings.ui.quick_library_expanded = state.quick_library_expanded;
    settings.ui.time_remaining_mode = state.settings.ui.time_remaining_mode();
    settings.ui.phase_zoom_factor = state.dj.phase_zoom_factor();

    // The mixer: the curve of the crossfader.
    settings.audio.crossfader_curve = config_curve(state.dj.crossfader_curve());

    settings
}

/// The controls of the mixer as the settings file carries them.
///
/// The wait of the faders is not a control of the mixer: it decides how
/// often the file of the user is touched, and not what the mixer sounds
/// like.  The value stays the way the user set it.
pub fn mixer_settings(state: &AppState) -> MixerSettings {
    let mut settings = MixerSettings::from(&state.dj.mixer_session());
    settings.save_debounce_ms = state.settings.mixer.save_debounce_ms;
    settings
}

/// The state of the drawer of a deck that the settings of the window carry.
fn deck_drawer_state(drawer: Option<DeckDrawer>) -> DeckDrawerState {
    drawer.map(DeckDrawer::state).unwrap_or_default()
}

/// The state of the drawer of the studio that the settings of the window carry.
fn studio_drawer_state(drawer: Option<StudioDrawer>) -> StudioDrawerState {
    drawer.map(StudioDrawer::state).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// The writer
// ---------------------------------------------------------------------------

/// A write of the settings file of the user that was asked for.
///
/// The write carries the number of the moment it was asked for: the
/// writer of the file uses the number to keep the writes in order, so
/// that a write that a newer write has already replaced never reaches
/// the file.
#[derive(Debug, Clone)]
pub struct SettingsWrite {
    /// The number of the write.
    sequence: u64,
    /// The settings the write carries.
    settings: Settings,
    /// The file the settings are written to.
    path: PathBuf,
}

impl SettingsWrite {
    /// Write the settings into the file of the user.
    ///
    /// The write is dropped when a newer write has already reached the
    /// file: the file of the user keeps the newer state of the window
    /// in that case.
    pub fn write(&self) -> Result<(), String> {
        let writer = writer_of(&self.path);
        let mut guard = lock(&writer);

        if self.sequence < guard.written {
            // A newer write is already in the file: this one is dropped.
            return Ok(());
        }

        // The write itself is the write of the core: the file is
        // written as a whole into a temporary file and renamed
        // afterwards, with the permissions SEC-004 demands.
        super::io::save_settings(&self.settings, &self.path)?;

        guard.written = self.sequence;
        guard.current = Some(self.settings.clone());

        // The write that waits is the one that reached the file.
        if guard
            .waiting
            .as_ref()
            .is_some_and(|waiting| waiting.sequence == self.sequence)
        {
            guard.waiting = None;
        }

        Ok(())
    }

    /// The settings the write carries.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The number of the write.
    ///
    /// The number orders the writes: a bigger number is a newer write.
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
}

/// The state of the writer of one file of the user.
#[derive(Debug, Default)]
struct FileWriter {
    /// The number of the newest write that was asked for.
    asked: u64,
    /// The number of the newest write that reached the file.
    written: u64,
    /// The settings that are in the file of the user.
    ///
    /// They are the settings of the newest write that reached the file.
    current: Option<Settings>,
    /// The write that waits for the file.
    ///
    /// The newest write is the one that waits: a change that waits for
    /// its write is never lost.
    waiting: Option<SettingsWrite>,
}

/// The writers of the files of the user, one writer per file.
///
/// The writers live as long as the application: from the first start to
/// the end, the file of the user is written by one writer at a time.
static WRITERS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<FileWriter>>>>> = OnceLock::new();

/// The writer of a file of the user.
fn writer_of(path: &Path) -> Arc<Mutex<FileWriter>> {
    let key = key_of(path);
    let registry = WRITERS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut writers = lock(registry);

    writers
        .entry(key)
        .or_insert_with(|| Arc::new(Mutex::new(FileWriter::default())))
        .clone()
}

/// The key under which a file is written.
///
/// The path is made absolute, so that two ways to name the same file
/// share one writer and one order of the writes.
fn key_of(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The lock of a writer, even when a thread panicked while it held it.
///
/// A panic inside a write must not take the settings of the user with
/// it: the lock is taken again and the file is written again.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ---------------------------------------------------------------------------
// Asking for a write and writing
// ---------------------------------------------------------------------------

/// Ask for a write of the settings file.
///
/// The answer is the write: it carries the settings and the number of
/// the moment the write was asked for.  The number is what keeps the
/// writes in order.
pub fn request(settings: Settings, path: PathBuf) -> SettingsWrite {
    let writer = writer_of(&path);
    let mut guard = lock(&writer);

    guard.asked += 1;
    let write = SettingsWrite {
        sequence: guard.asked,
        settings,
        path,
    };

    // The newest write is the one that waits.
    guard.waiting = Some(write.clone());

    write
}

/// Ask for a write of the settings of the window.
pub fn request_snapshot(state: &AppState) -> SettingsWrite {
    request(snapshot(state), state.settings_path.clone())
}

/// The task that writes the settings into the file of the user.
///
/// The write happens in the background, so that the interface stays
/// responsive; the answer of the task tells the window that the file of
/// the user is current.  The answer carries the number of the write and
/// the settings that were written: the window needs the number to
/// recognise an answer that arrives late (Wave 49).
pub fn write_task(write: SettingsWrite) -> Task<Message> {
    let sequence = write.sequence();
    let settings = write.settings().clone();

    Task::perform(
        async move {
            write.write()?;
            tracing::debug!(sequence, "the settings of the user were written");
            Ok(Box::new(SavedSettings::new(sequence, settings)))
        },
        Message::SettingsSaved,
    )
}

/// Write the settings of the window into the file of the user.
///
/// Every write of the shell goes through this function, so that the
/// file of the user is written by one writer at a time and in the order
/// the writes were asked for.
pub fn persist(state: &AppState) -> Task<Message> {
    write_task(request_snapshot(state))
}

/// Write the settings into the file of the user, now.
///
/// The write takes the next number of the writer: it is the newest
/// write of the file, and a write that waits is not needed any more.
pub fn write_now(settings: &Settings, path: &Path) -> Result<(), String> {
    let writer = writer_of(path);
    let sequence = {
        let mut guard = lock(&writer);
        guard.asked += 1;
        guard.asked
    };

    let write = SettingsWrite {
        sequence,
        settings: settings.clone(),
        path: path.to_path_buf(),
    };

    write.write()?;

    // The write that waits is older than this one: it is not needed any
    // more.
    lock(&writer).waiting = None;

    Ok(())
}

/// Write the settings that wait, now.
///
/// The answer is `true` when the file of the user was written.  A
/// window that waits for nothing writes nothing.
pub fn flush(state: &AppState) -> Result<bool, String> {
    let path = state.settings_path.clone();
    let writer = writer_of(&path);

    if lock(&writer).waiting.is_none() {
        // Nothing waits: the file of the user is already current.
        return Ok(false);
    }

    // The snapshot of the window is newer than the write that waits.
    request_snapshot(state).write()?;

    Ok(true)
}

/// The settings that are in the file of the user.
///
/// The answer is the settings of the newest write that reached the file:
/// a message of an older write that arrives late takes over the newest
/// ones, so that the window and the file cannot disagree.
///
/// The answer is `None` when the file was never written by this writer.
pub fn current(path: &Path) -> Option<Settings> {
    let writer = writer_of(path);
    let settings = lock(&writer).current.clone();
    settings
}

/// The number of the newest write that was asked for.
///
/// The number orders the writes of the file: a write that carries a
/// smaller number than this one was replaced by a newer write.  The
/// answer of such a write must not take the window back to an older
/// state (Wave 49).
///
/// The answer is `0` when the file was never written by this writer.
pub fn asked_sequence(path: &Path) -> u64 {
    let writer = writer_of(path);
    let sequence = lock(&writer).asked;
    sequence
}

/// The number of the newest write that reached the file.
///
/// The answer is `0` when the file was never written by this writer.
#[cfg(test)]
pub fn written_sequence(path: &Path) -> u64 {
    let writer = writer_of(path);
    let sequence = lock(&writer).written;
    sequence
}
