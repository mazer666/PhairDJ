// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/mixer_session.rs — the persistence of the controls of the mixer.
//!
//! The split cue, the blend of the cue bus, the gain of the cue bus and
//! the gain of the master output are settings of the user: the studio
//! changes them right away, and this module writes them into the
//! settings file, so that the next start of PhairDJ begins with the
//! mixer the DJ left.
//!
//! The file is written as a whole, like every other save of the settings:
//! the file of the user is never edited in place, and the write is
//! atomic.
//!
//! The faders wait before they are written.  A fader sends a message
//! per step of the mouse, and a DJ that turns a fader sends dozens of
//! them per second; writing the file of the user for every step would
//! fill the disk with writes that all carry the same value.  The studio
//! waits for the fader to rest and writes once (see
//! [`save_debounce`]).
//!
//! A switch is a decision and not a movement: the split of the cue bus
//! is written right away, even while a fader waits.
//!
//! The wait ends when the application ends: a fader that moved in the
//! last moments of the session is written without waiting, so the mixer
//! the DJ left is the mixer the next start begins with (see
//! [`flush_if_dirty`]).

use std::time::{Duration, Instant};

use iced::Task;

use phairdj_core::config::{save_debounce, MixerSettings, Settings};

use crate::dj::{DjMessage, MixerSession};

use super::{save_settings, AppState, Message};

/// How long the studio waits before the controls of the mixer are written.
///
/// A fader that rests for this long is written once.  The wait is a
/// setting of the user (`mixer.save_debounce_ms` in the settings file),
/// so that a DJ who works on a slow machine can give the file of the
/// user more room.
fn debounce_of(state: &AppState) -> Duration {
    save_debounce(state.settings.mixer.save_debounce_ms())
}

/// The controls of the mixer as the settings file carries them.
///
/// The wait of the faders is not a control of the mixer: it is a
/// setting of the user, and it stays the way the user set it.
fn mixer_settings_of(state: &AppState, session: &MixerSession) -> MixerSettings {
    let mut settings = MixerSettings::from(session);
    settings.save_debounce_ms = state.settings.mixer.save_debounce_ms;
    settings
}

/// How a change of the controls of the mixer reaches the file of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerEdit {
    /// A fader moved.
    ///
    /// The change is continuous: it waits for the fader to rest before
    /// the file of the user is written.
    Continuous,
    /// A switch was thrown.
    ///
    /// The change is a decision of the DJ: the file of the user is
    /// written right away.
    Discrete,
}

/// The kind of change a message of the studio carries, if it changes the
/// controls of the mixer at all.
///
/// The messages that do not touch the mixer return `None`: they leave
/// the file of the user alone.
pub fn classify_edit(message: &DjMessage) -> Option<MixerEdit> {
    match message {
        DjMessage::SetCueMix(_) | DjMessage::SetCueGain(_) | DjMessage::SetMasterGain { .. } => {
            Some(MixerEdit::Continuous)
        }
        DjMessage::ToggleCueSplit => Some(MixerEdit::Discrete),
        _ => None,
    }
}

/// The settings of the window with the controls of the mixer.
///
/// The controls are read from the studio, because the studio owns them:
/// the file that is written is the file the user expects, the one the
/// "Save" button writes.
///
/// The music root of the window is taken over as well, so that the file
/// that is written is the file the user expects.
pub fn settings_with_mixer(state: &AppState) -> Settings {
    let mut settings = state.settings.clone();
    settings.mixer = mixer_settings_of(state, &state.dj.mixer_session());
    settings.library.music_root = state.music_root_input.trim().to_string();
    settings
}

/// Write the controls of the mixer into the settings of the user.
///
/// The settings of the window are updated right away, so the panel shows
/// the mixer that is active; the file itself is written in the
/// background, so the interface stays responsive.
pub fn persist_mixer(state: &mut AppState) -> Task<Message> {
    let settings = settings_with_mixer(state);
    state.settings.mixer = settings.mixer;
    state.mixer_session_writes += 1;

    let path = state.settings_path.clone();

    Task::perform(
        async move {
            save_settings(&settings, &path)?;
            Ok(Box::new(settings))
        },
        Message::SettingsSaved,
    )
}

/// Write the controls of the mixer into the settings, if they changed.
///
/// A fader that moved waits: the change is marked as pending and the
/// file of the user is written when the fader rests (see
/// [`flush_due`]).  A switch that was thrown is written right away; a
/// change without a kind — the bridge of the agent moved the mixer — is
/// written as well, because it is rare and it is a decision of the DJ.
pub fn persist_mixer_edit(
    state: &mut AppState,
    before: MixerSession,
    edit: Option<MixerEdit>,
) -> Task<Message> {
    let after = state.dj.mixer_session();

    if after == before {
        return Task::none();
    }

    match edit {
        Some(MixerEdit::Continuous) => {
            // The settings of the window follow right away, so that the
            // panel shows the mixer that is active and the "Save" button
            // carries the value the fader stands on; the file of the
            // user waits for the fader to rest.
            state.settings.mixer = mixer_settings_of(state, &after);
            state.mixer_session_dirty_at = Some(Instant::now());
            Task::none()
        }
        _ => {
            // A switch was thrown: the file of the user is written now.
            // The write carries the faders that waited as well, so the
            // wait is over.
            state.mixer_session_dirty_at = None;
            persist_mixer(state)
        }
    }
}

/// Write the controls of the mixer when the fader has rested.
///
/// The window of the studio (33 ms) calls this on every tick: the file
/// of the user is written when the last change of a fader is at least
/// the wait of the user old.  `None` means that nothing was due.
pub fn flush_due(state: &mut AppState, now: Instant) -> Option<Task<Message>> {
    let dirty_at = state.mixer_session_dirty_at?;

    if now.duration_since(dirty_at) < debounce_of(state) {
        return None;
    }

    state.mixer_session_dirty_at = None;

    Some(persist_mixer(state))
}

/// Write the controls of the mixer that still wait, without waiting.
///
/// The faders wait the wait of the user before the file of the user is
/// written.  When the application ends inside that window, the wait would
/// take the change of the DJ with it: the file is written right away
/// instead, so the mixer of the next start is the mixer the DJ left
/// (MIXER-011).
///
/// The write is the same write of [`persist_mixer`] — the file of the user
/// is written as a whole and atomically — but it happens in the thread
/// that ends the application, so the answer is known before the process
/// goes away.
///
/// The answer is `true` when the file was written.  A failure is reported
/// in the log of the application: the file of the user is not lost, the
/// write simply did not happen.
pub fn flush_if_dirty(state: &mut AppState) -> bool {
    if state.mixer_session_dirty_at.is_none() {
        // Nothing waits: the file of the user is already current.
        return false;
    }

    state.mixer_session_dirty_at = None;

    let settings = settings_with_mixer(state);
    state.settings.mixer = settings.mixer;
    state.mixer_session_writes += 1;

    let path = state.settings_path.clone();

    match save_settings(&settings, &path) {
        Ok(()) => true,
        Err(error) => {
            tracing::error!(%error, "the controls of the mixer could not be written");
            false
        }
    }
}
