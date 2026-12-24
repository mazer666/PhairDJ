// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! app/audio_devices.rs — the choice of the output device.
//!
//! The output device of the audio stream is a setting of the user: the
//! panel writes it into `settings.audio.output_device` and the next
//! start of PhairDJ opens the engine on that device.
//!
//! The list of the devices comes from the audio engine itself, so the
//! panel only ever shows devices that really exist.  The empty name
//! stands for the device of the system.

use super::AppState;

/// Read the output devices of the system again.
///
/// The list is read at the start of the application and whenever the
/// user asks for it; a device that is plugged in while PhairDJ runs
/// shows up after a refresh.
pub fn refresh_output_devices(state: &mut AppState) {
    state.output_devices = phairdj_audio::list_output_devices();
}

/// Choose the output device of the audio stream.
///
/// An empty name selects the device of the system.  The choice is kept
/// in the settings of the window; the engine is opened on the next
/// start of PhairDJ, because the stream is opened once and is not
/// reopened while the application runs.
pub fn select_output_device(state: &mut AppState, device: String) {
    let name = device.trim();

    state.settings.audio.output_device = if name.is_empty() {
        String::new()
    } else {
        name.to_string()
    };
}
