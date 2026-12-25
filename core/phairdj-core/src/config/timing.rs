// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! The timing thresholds of the interface and of the persistence.
//!
//! Two waits belong to the interface and not to the audio path:
//!
//!   * the window of the double click — the time the two clicks of a
//!     double click may lie apart;
//!   * the wait of the faders — the time a fader rests before the file
//!     of the user is written.
//!
//! Both are settings of the user, so that a DJ who works on a slow
//! machine can give the interface more room.  The values live here and
//! not in the shell, so that the shell reads them from
//! `phairdj_core::config` like every other value (AGENTS.md, rule 1.5).

use std::time::Duration;

use super::sections::{MixerSettings, UiSettings};

/// The window of the double click, in milliseconds.
pub const DOUBLE_CLICK_MS_DEFAULT: u32 = 400;

/// The shortest window of the double click, in milliseconds.
///
/// A window below this value would turn two deliberate clicks into a
/// double click.
pub const DOUBLE_CLICK_MS_MIN: u32 = 150;

/// The longest window of the double click, in milliseconds.
///
/// A window above this value would turn two single clicks into a double
/// click.
pub const DOUBLE_CLICK_MS_MAX: u32 = 1000;

/// The wait of the faders before the file of the user is written, in
/// milliseconds.
pub const SAVE_DEBOUNCE_MS_DEFAULT: u32 = 500;

/// The shortest wait of the faders, in milliseconds.
pub const SAVE_DEBOUNCE_MS_MIN: u32 = 100;

/// The longest wait of the faders, in milliseconds.
pub const SAVE_DEBOUNCE_MS_MAX: u32 = 5000;

/// Pull a window of the double click back into the range of the
/// interface.
///
/// A file of the user that carries a value outside the range is pulled
/// back, so that the shell never judges a click against a window it
/// cannot use.
pub fn clamp_double_click_ms(milliseconds: u32) -> u32 {
    milliseconds.clamp(DOUBLE_CLICK_MS_MIN, DOUBLE_CLICK_MS_MAX)
}

/// Pull a wait of the faders back into the range of the interface.
pub fn clamp_save_debounce_ms(milliseconds: u32) -> u32 {
    milliseconds.clamp(SAVE_DEBOUNCE_MS_MIN, SAVE_DEBOUNCE_MS_MAX)
}

/// The window of the double click as a duration.
pub fn double_click_window(milliseconds: u32) -> Duration {
    Duration::from_millis(u64::from(clamp_double_click_ms(milliseconds)))
}

/// The wait of the faders as a duration.
pub fn save_debounce(milliseconds: u32) -> Duration {
    Duration::from_millis(u64::from(clamp_save_debounce_ms(milliseconds)))
}

// ---------------------------------------------------------------------------
// The settings that carry the thresholds
// ---------------------------------------------------------------------------

impl UiSettings {
    /// The window of the double click, in milliseconds.
    ///
    /// The value is the one of the file of the user, pulled back into
    /// the range of the interface: the shell never judges a click
    /// against a window it cannot use.
    pub fn double_click_ms(&self) -> u32 {
        clamp_double_click_ms(self.double_click_ms)
    }
}

impl MixerSettings {
    /// The wait of the faders before the file of the user is written, in
    /// milliseconds.
    ///
    /// The value is the one of the file of the user, pulled back into
    /// the range of the interface.
    pub fn save_debounce_ms(&self) -> u32 {
        clamp_save_debounce_ms(self.save_debounce_ms)
    }
}
