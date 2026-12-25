// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/settings_apply.rs — the settings that take effect right away.
//!
//! The audio settings are applied live: when the user writes a new
//! output device, cue device, sample rate or buffer size, the audio
//! streams are opened again with the new configuration and the decks keep
//! their state.  A restart of PhairDJ is not needed any more.
//!
//! The reopening itself lives in the studio (see `dj/reopen.rs`); this
//! module decides whether it is needed and tells the user what it did.

use phairdj_core::config::Settings;

use crate::dj::{stream_settings, ReopenOutcome};

use super::AppState;

/// A change of the settings of the level meter.
///
/// The four numbers of the meter are the floor of the scale, the
/// threshold of the limiter, the time of the peak hold and the time of
/// the clip latch.  The enum names the one the user changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeterChange {
    /// The floor of the scale, in dBFS.
    Floor(f32),
    /// The threshold of the limiter, in dBFS.
    LimiterThreshold(f32),
    /// The time the peak hold keeps a peak, in seconds.
    PeakHold(f32),
    /// The time a clip stays visible, in seconds.
    ClipLatch(f32),
}

/// Take a change of the meter over and apply it to the studio.
///
/// The value is written into the settings of the window and handed to
/// the studio at once: the meter of the master, the peak hold and the
/// clip latches of the master and of the channels follow the new value
/// without a restart.  Save writes the value into the settings file.
pub fn apply_meter_change(state: &mut AppState, change: MeterChange) {
    match change {
        MeterChange::Floor(value) => state.settings.audio.meter_floor_dbfs = value,
        MeterChange::LimiterThreshold(value) => state.settings.audio.limiter_threshold_dbfs = value,
        MeterChange::PeakHold(value) => state.settings.audio.peak_hold_seconds = value,
        MeterChange::ClipLatch(value) => state.settings.audio.clip_latch_seconds = value,
    }

    // The studio takes the clamped values over: a value outside of the
    // range the meter accepts is brought back into it.
    state.dj.set_meter_settings(state.settings.audio.meter());
    state.settings_notice = Some(meter_notice(change));
}

/// The message that tells the user what a change of the meter did.
fn meter_notice(change: MeterChange) -> String {
    let value = match change {
        MeterChange::Floor(value) => format!("the floor of the scale is {value:.0} dBFS"),
        MeterChange::LimiterThreshold(value) => {
            format!("the limiter warns from {value:.1} dBFS")
        }
        MeterChange::PeakHold(value) => format!("the peak hold keeps a peak for {value:.1} s"),
        MeterChange::ClipLatch(value) => format!("a clip stays visible for {value:.0} s"),
    };

    format!(
        "Applied live: {value}. The meter of the master and the clip latches of the channels follow the new value; Save writes it into the settings file."
    )
}

/// Take a change of the settings of the platter over and apply it.
///
/// The length of the ramp of the vinyl brake and the range of the jog
/// bend are settings of the user: the studio takes them over at once,
/// so that the next brake and the next bend use them.  Save writes the
/// value into the settings file.
pub fn apply_platter_change(state: &mut AppState, change: PlatterChange) {
    match change {
        PlatterChange::VinylBrakeDuration(milliseconds) => {
            state.settings.platter.vinyl_brake_duration_ms = milliseconds
        }
        PlatterChange::JogBendRange(preset) => {
            let (minimum, maximum) = preset.bounds();
            state.settings.platter.jog_bend_min = minimum;
            state.settings.platter.jog_bend_max = maximum;
        }
    }

    // The studio takes the clamped values over: a hand-edited settings
    // file cannot ask for a ramp or a bend the engine refuses.
    state
        .dj
        .set_platter_settings(state.settings.platter.clone());
    state.settings_notice = Some(platter_notice(change));
}

/// A change of the settings of the platter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlatterChange {
    /// The length of the ramp of the vinyl brake, in milliseconds.
    VinylBrakeDuration(u32),
    /// The range of the jog bend.
    JogBendRange(crate::jog_bend_presets::JogBendPreset),
}

/// The message that tells the user what a change of the platter did.
fn platter_notice(change: PlatterChange) -> String {
    let (value, effect) = match change {
        PlatterChange::VinylBrakeDuration(milliseconds) => (
            format!("the vinyl brake ramps over {milliseconds} ms"),
            "the next brake of a deck uses the new ramp",
        ),
        PlatterChange::JogBendRange(preset) => {
            let (minimum, maximum) = preset.bounds();

            (
                format!("the jog bend runs from {minimum:.2} to {maximum:.2} times the speed"),
                "the next bend of a deck uses the new range",
            )
        }
    };

    format!("Applied live: {value}. {effect}; Save writes it into the settings file.")
}

/// Take the written settings over and apply what has to be applied.
///
/// The audio streams are opened again when one of their values changed;
/// every other setting is read by the panels and by the studio at the
/// moment it is used.
pub fn apply_saved_settings(state: &mut AppState, settings: Settings) {
    let before = stream_settings(&state.settings);

    state.settings = settings;
    state.resolve_music_root();
    state.last_error = None;

    // The auto gain takes the new settings over: the target loudness
    // of the user decides how loud a track plays from now on.
    state
        .dj
        .set_auto_gain_settings(&state.settings.audio.auto_gain());

    // The fallback tempo takes the new settings over as well: the
    // beat-roll of a deck without an analysed tempo runs with it.
    state
        .dj
        .set_fallback_bpm(state.settings.audio.fallback_bpm());

    // The level meter of the master takes the new settings over too:
    // the floor of the scale, the threshold of the limiter and the
    // times of the meter follow the file without a restart.
    state.dj.set_meter_settings(state.settings.audio.meter());

    // The platter takes the new settings over as well: the length of
    // the ramp of the vinyl brake and the range of the jog bend follow
    // the file without a restart.
    state
        .dj
        .set_platter_settings(state.settings.platter.clone());

    let after = stream_settings(&state.settings);

    if before == after {
        state.settings_notice = Some(saved_notice(state, None));
        return;
    }

    let outcome = state.dj.reopen_audio(&state.settings);

    if let Some(error) = outcome.error.as_ref() {
        state.last_error = Some(error.clone());
    }

    state.settings_notice = Some(saved_notice(state, Some(&outcome)));
}

/// Open the audio streams again with the settings of the window.
///
/// The action is the way to the user to apply the audio settings without
/// writing the settings file: it is useful when a device was plugged in
/// while PhairDJ runs.
pub fn apply_audio_settings(state: &mut AppState) {
    let outcome = state.dj.reopen_audio(&state.settings);

    state.last_error = outcome.error.clone();
    state.settings_notice = Some(reopened_notice(state, &outcome));
}

/// The message that tells the user what the save of the settings did.
///
/// The audio settings are applied live, so the message says that the
/// streams were opened again instead of asking for a restart.
fn saved_notice(state: &AppState, outcome: Option<&ReopenOutcome>) -> String {
    let path = state.settings_path.display().to_string();

    let Some(outcome) = outcome else {
        return format!("The settings were saved to {path}.");
    };

    if outcome.engine_ready {
        return format!(
            "The settings were saved to {path}. Applied live on Save: the audio streams run at {} Hz and {} frames.",
            state.dj.sample_rate(),
            state.dj.buffer_size()
        );
    }

    format!(
        "The settings were saved to {path}. The audio streams could not be opened again: {}",
        outcome.error.as_deref().unwrap_or("no audio device")
    )
}

/// The message that tells the user what the manual reopening did.
fn reopened_notice(state: &AppState, outcome: &ReopenOutcome) -> String {
    if outcome.engine_ready {
        return format!(
            "The audio streams were opened again ({} Hz, {} frames).",
            state.dj.sample_rate(),
            state.dj.buffer_size()
        );
    }

    format!(
        "The audio streams could not be opened again: {}",
        outcome.error.as_deref().unwrap_or("no audio device")
    )
}
