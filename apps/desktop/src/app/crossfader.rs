// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/crossfader.rs — the persistence of the curve of the crossfader.
//!
//! The curve of the crossfader is a setting of the user (MIXER-003).  The
//! studio changes the curve of the engine right away; this module writes
//! the curve into the settings file, so that the next start of PhairDJ
//! mixes with the curve the DJ chose.
//!
//! The write goes through the one writer of the settings file (see
//! `app/settings_writer.rs`): the file of the user is written as a
//! whole, like every other save of the settings, and the write is
//! atomic.

use iced::Task;

use phairdj_audio::CrossfaderCurve;
use phairdj_core::config::Settings;

use crate::dj::config_curve;

use super::{settings_writer, AppState, Message};

/// The settings of the window with the curve of the crossfader.
///
/// The music root of the window is taken over as well, so the file that
/// is written is the file the user expects: the one the "Save" button
/// writes.
pub fn settings_with_curve(state: &AppState, curve: CrossfaderCurve) -> Settings {
    let mut settings = settings_writer::snapshot(state);
    settings.audio.crossfader_curve = config_curve(curve);
    settings
}

/// Write the curve of the crossfader into the settings of the user.
///
/// The settings of the window are updated right away, so the panel shows
/// the curve that is active; the file itself is written in the
/// background, so the interface stays responsive.
pub fn persist_curve(state: &mut AppState, curve: CrossfaderCurve) -> Task<Message> {
    state.settings.audio.crossfader_curve = config_curve(curve);

    let settings = settings_with_curve(state, curve);

    settings_writer::write_task(settings_writer::request(
        settings,
        state.settings_path.clone(),
    ))
}
