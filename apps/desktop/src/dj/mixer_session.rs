// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/mixer_session.rs — the controls of the mixer the studio remembers.
//!
//! The split cue, the blend of the cue bus, the gain of the cue bus and
//! the gain of the master output are settings of the user: the studio
//! writes them into the settings file, so that the next start of PhairDJ
//! begins with the mixer the DJ left.
//!
//! The controls live in the state of the session (the mixer owns them);
//! the setting lives in the file of the user.  This module carries the
//! four values from the one into the other, so that the studio carries
//! no second copy of them.

use phairdj_core::config::{setting_value, MixerSettings, SAVE_DEBOUNCE_MS_DEFAULT};

use super::{DjState, EngineCommand};

/// The four controls of the mixer that the studio remembers.
///
/// The values are the ones of the session: the studio holds them in its
/// mixer, and the settings file carries them between two starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixerSession {
    /// True while the cue bus is split.
    pub cue_split_enabled: bool,
    /// The blend of the cue bus, 0.0 = cue only, 1.0 = master only.
    pub cue_mix: f32,
    /// The gain of the cue bus.
    pub cue_gain: f32,
    /// The gain of the master output.
    pub master_gain: f32,
}

impl MixerSession {
    /// The controls of the mixer, as the studio holds them.
    pub fn of(state: &DjState) -> MixerSession {
        let mixer = state.mixer();
        MixerSession {
            cue_split_enabled: mixer.cue_split_enabled,
            cue_mix: mixer.cue_mix,
            cue_gain: mixer.cue_gain,
            master_gain: mixer.master_gain,
        }
    }
}

impl From<&MixerSettings> for MixerSession {
    fn from(settings: &MixerSettings) -> Self {
        let settings = settings.sanitized();
        MixerSession {
            cue_split_enabled: settings.cue_split_enabled,
            cue_mix: settings.cue_mix as f32,
            cue_gain: settings.cue_gain as f32,
            master_gain: settings.master_gain as f32,
        }
    }
}

impl From<&MixerSession> for MixerSettings {
    fn from(session: &MixerSession) -> Self {
        MixerSettings {
            cue_split_enabled: session.cue_split_enabled,
            // The studio works with single precision numbers; the file
            // of the user carries them as decimals with three places.
            cue_mix: setting_value(session.cue_mix),
            cue_gain: setting_value(session.cue_gain),
            master_gain: setting_value(session.master_gain),
            // The wait of the faders is not a control of the mixer: it
            // decides how often the file of the user is touched.  The
            // studio keeps the value the user set (see
            // `app::mixer_session`), so the default is only the value
            // of a session that never carried a wait.
            save_debounce_ms: SAVE_DEBOUNCE_MS_DEFAULT,
        }
    }
}

impl DjState {
    /// The controls of the mixer, as the studio holds them.
    pub fn mixer_session(&self) -> MixerSession {
        MixerSession::of(self)
    }

    /// Put the mixer into the state the settings of the user describe.
    ///
    /// The start of the application calls this: the studio begins with
    /// the mixer the DJ left.
    pub fn apply_mixer_session(&mut self, session: &MixerSession) {
        self.set_master_gain(session.master_gain);
        self.set_cue_mix(session.cue_mix);
        self.set_cue_gain(session.cue_gain);
        self.set_cue_split_enabled(session.cue_split_enabled);
    }

    /// Split the cue bus or release the split.
    ///
    /// Split: the left channel of the headphones carries the cue bus and
    /// the right channel carries the master bus, so that the DJ hears the
    /// cued deck and the room at the same time.  Released: both channels
    /// carry the normal blend of the cue signal and the master signal.
    pub fn set_cue_split_enabled(&mut self, enabled: bool) {
        if let Some(engine) = self.engine.clone() {
            engine.set_cue_split(enabled);
            self.dispatched.push(EngineCommand::SetCueSplit { enabled });
        }

        self.mixer.cue_split_enabled = enabled;
    }
}
