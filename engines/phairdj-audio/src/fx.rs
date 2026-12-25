// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! fx.rs — The DJ effects of the engine: stereo echo/delay and reverb.
//!
//! Every deck carries two effects behind its equaliser and its channel
//! filter and in front of its channel fader, so the cue bus and the master
//! output both hear them:
//!
//!  - a stereo echo, a delay line with a feedback path, and
//!  - a stereo reverb, a Schroeder network of comb and all-pass filters.
//!
//! The wet mix of an effect is the amount of the effect that is added to the
//! dry signal; a wet mix of `0.0` leaves the signal untouched.
//!
//! This module holds the C bindings of the effects and the safe facade on top
//! of them.  It is the third part of the FFI layer of this crate; like
//! `ffi.rs`, `cue.rs` and `tempo.rs` it contains `unsafe` blocks, and no
//! other module does.

use crate::ffi::PhairdjEngine;
use crate::types::{self, Result};
use crate::{check_deck, Engine};

use std::os::raw::c_float;

extern "C" {
    pub fn phairdj_engine_set_fx_echo(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        wet: c_float,
        feedback: c_float,
        delay_ms: c_float,
    ) -> types::PhairdjResult;

    pub fn phairdj_engine_set_fx_reverb(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        wet: c_float,
        decay: c_float,
    ) -> types::PhairdjResult;

    pub fn phairdj_engine_set_fx_flanger(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        wet: c_float,
        rate_hz: c_float,
        depth: c_float,
        feedback: c_float,
    ) -> types::PhairdjResult;

    pub fn phairdj_engine_set_fx_phaser(
        engine: *mut PhairdjEngine,
        deck_index: u32,
        wet: c_float,
        rate_hz: c_float,
        depth: c_float,
        feedback: c_float,
    ) -> types::PhairdjResult;
}

// ---------------------------------------------------------------------------
// Safe wrappers
// ---------------------------------------------------------------------------

fn set_fx_echo(
    engine: *mut PhairdjEngine,
    deck: u32,
    wet: c_float,
    feedback: c_float,
    delay_ms: c_float,
) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_fx_echo(engine, deck, wet, feedback, delay_ms) }
}

fn set_fx_reverb(
    engine: *mut PhairdjEngine,
    deck: u32,
    wet: c_float,
    decay: c_float,
) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_fx_reverb(engine, deck, wet, decay) }
}

fn set_fx_flanger(
    engine: *mut PhairdjEngine,
    deck: u32,
    wet: c_float,
    rate_hz: c_float,
    depth: c_float,
    feedback: c_float,
) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_fx_flanger(engine, deck, wet, rate_hz, depth, feedback) }
}

fn set_fx_phaser(
    engine: *mut PhairdjEngine,
    deck: u32,
    wet: c_float,
    rate_hz: c_float,
    depth: c_float,
    feedback: c_float,
) -> types::PhairdjResult {
    // SAFETY: handle non-null.
    unsafe { phairdj_engine_set_fx_phaser(engine, deck, wet, rate_hz, depth, feedback) }
}

/// Clamp a float into a range; a value that is not finite becomes the low end.
fn clamp_finite(value: f32, low: f32, high: f32) -> f32 {
    if !value.is_finite() {
        return low;
    }
    value.clamp(low, high)
}

impl Engine {
    // ----- Stereo echo --------------------------------------------------

    /// Set the stereo echo of a deck.
    ///
    /// * `wet` — amount of the echo added to the dry signal (0.0 … 1.0).
    /// * `feedback` — feedback of the delay line (0.0 … 0.9).
    /// * `delay_ms` — delay time of the echo in milliseconds (20 … 1500).
    ///
    /// Values outside the accepted range are clamped, not refused.  Every
    /// parameter is ramped inside the engine, so no change clicks.
    pub fn set_fx_echo(&self, deck: u32, wet: f32, feedback: f32, delay_ms: f32) -> Result<()> {
        check_deck(deck)?;
        let res = set_fx_echo(
            self.handle,
            deck,
            clamp_finite(wet, 0.0, 1.0),
            clamp_finite(feedback, 0.0, FX_ECHO_FEEDBACK_MAX),
            clamp_finite(delay_ms, FX_ECHO_DELAY_MIN_MS, FX_ECHO_DELAY_MAX_MS),
        );
        types::check_result(res)
    }

    // ----- Stereo reverb ------------------------------------------------

    /// Set the stereo reverb of a deck.
    ///
    /// * `wet` — amount of the reverb added to the dry signal (0.0 … 1.0).
    /// * `decay` — decay of the room, the feedback of the comb filters
    ///   (0.0 … 0.95).
    ///
    /// Values outside the accepted range are clamped, not refused.  Every
    /// parameter is ramped inside the engine, so no change clicks.
    pub fn set_fx_reverb(&self, deck: u32, wet: f32, decay: f32) -> Result<()> {
        check_deck(deck)?;
        let res = set_fx_reverb(
            self.handle,
            deck,
            clamp_finite(wet, 0.0, 1.0),
            clamp_finite(decay, 0.0, FX_REVERB_DECAY_MAX),
        );
        types::check_result(res)
    }

    // ----- Stereo flanger -----------------------------------------------

    /// Set the stereo flanger of a deck.
    ///
    /// * `wet` — amount of the flanger added to the dry signal (0.0 … 1.0).
    /// * `rate_hz` — rate of the LFO in Hz (0.05 … 8.0).
    /// * `depth` — depth of the modulation (0.0 … 1.0).
    /// * `feedback` — feedback of the delay line (0.0 … 0.9).
    ///
    /// Values outside the accepted range are clamped, not refused.  Every
    /// parameter is ramped inside the engine, so no change clicks.
    pub fn set_fx_flanger(
        &self,
        deck: u32,
        wet: f32,
        rate_hz: f32,
        depth: f32,
        feedback: f32,
    ) -> Result<()> {
        check_deck(deck)?;
        let res = set_fx_flanger(
            self.handle,
            deck,
            clamp_finite(wet, 0.0, 1.0),
            clamp_finite(
                rate_hz,
                FX_MODULATION_RATE_MIN_HZ,
                FX_MODULATION_RATE_MAX_HZ,
            ),
            clamp_finite(depth, 0.0, 1.0),
            clamp_finite(feedback, 0.0, FX_MODULATION_FEEDBACK_MAX),
        );
        types::check_result(res)
    }

    // ----- Stereo phaser ------------------------------------------------

    /// Set the stereo phaser of a deck.
    ///
    /// * `wet` — amount of the phaser added to the dry signal (0.0 … 1.0).
    /// * `rate_hz` — rate of the LFO in Hz (0.05 … 8.0).
    /// * `depth` — depth of the modulation (0.0 … 1.0).
    /// * `feedback` — feedback of the cascade (0.0 … 0.9).
    ///
    /// Values outside the accepted range are clamped, not refused.  Every
    /// parameter is ramped inside the engine, so no change clicks.
    pub fn set_fx_phaser(
        &self,
        deck: u32,
        wet: f32,
        rate_hz: f32,
        depth: f32,
        feedback: f32,
    ) -> Result<()> {
        check_deck(deck)?;
        let res = set_fx_phaser(
            self.handle,
            deck,
            clamp_finite(wet, 0.0, 1.0),
            clamp_finite(
                rate_hz,
                FX_MODULATION_RATE_MIN_HZ,
                FX_MODULATION_RATE_MAX_HZ,
            ),
            clamp_finite(depth, 0.0, 1.0),
            clamp_finite(feedback, 0.0, FX_MODULATION_FEEDBACK_MAX),
        );
        types::check_result(res)
    }

    /// Set all four effects of a deck back to their delivered state.
    ///
    /// Every wet mix goes to `0.0`, so the deck is dry again.
    pub fn clear_fx(&self, deck: u32) -> Result<()> {
        check_deck(deck)?;
        self.set_fx_echo(deck, 0.0, 0.0, 250.0)?;
        self.set_fx_reverb(deck, 0.0, 0.0)?;
        self.set_fx_flanger(deck, 0.0, FX_MODULATION_RATE_DEFAULT_HZ, 0.0, 0.0)?;
        self.set_fx_phaser(deck, 0.0, FX_MODULATION_RATE_DEFAULT_HZ, 0.0, 0.0)?;
        Ok(())
    }
}

/// Lowest accepted delay time of the echo, in milliseconds.
pub const FX_ECHO_DELAY_MIN_MS: f32 = 20.0;

/// Highest accepted delay time of the echo, in milliseconds.
pub const FX_ECHO_DELAY_MAX_MS: f32 = 1500.0;

/// Highest accepted feedback of the echo.
pub const FX_ECHO_FEEDBACK_MAX: f32 = 0.9;

/// Highest accepted decay of the reverb.
pub const FX_REVERB_DECAY_MAX: f32 = 0.95;

/// Lowest accepted rate of the modulation LFO, in hertz.
pub const FX_MODULATION_RATE_MIN_HZ: f32 = 0.05;

/// Highest accepted rate of the modulation LFO, in hertz.
pub const FX_MODULATION_RATE_MAX_HZ: f32 = 8.0;

/// Rate of the modulation LFO the engine starts with, in hertz.
pub const FX_MODULATION_RATE_DEFAULT_HZ: f32 = 0.5;

/// Highest accepted feedback of the modulated effects.
pub const FX_MODULATION_FEEDBACK_MAX: f32 = 0.9;
