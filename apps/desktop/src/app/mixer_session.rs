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

use iced::Task;

use phairdj_core::config::{MixerSettings, Settings};

use crate::dj::MixerSession;

use super::{save_settings, AppState, Message};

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
    settings.mixer = MixerSettings::from(&state.dj.mixer_session());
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
/// The controls are compared with the ones the studio had before the
/// change: a mixer that did not move does not touch the file of the
/// user.
pub fn persist_changed_mixer(state: &mut AppState, before: MixerSession) -> Task<Message> {
    let after = state.dj.mixer_session();

    if after == before {
        return Task::none();
    }

    persist_mixer(state)
}
