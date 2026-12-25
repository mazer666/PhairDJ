// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! mixer.rs — The M2 mixer chain of the engine.
//!
//! This module groups the controls that belong to the mixer of the native
//! engine (MIXER-001 … MIXER-007) and the deck features that the mixer
//! depends on (DECK-003 cue points, DECK-004 loop region):
//!
//!  - equaliser: linear gain, decibel gain and band kill
//!  - channel filter and its resonance
//!  - channel trim: the gain of the whole channel
//!  - parameter smoothing
//!  - panic mute
//!  - deck and master level meters
//!  - cue points and the loop region
//!  - underrun counter and offline rendering
//!
//! The cue bus (AUDIO-009) lives in its own module, `cue`.
//!
//! Every method validates its arguments before the call and converts the
//! native result code into a `BridgeError`, so no `unsafe` leaks out of this
//! module.

use crate::ffi;
use crate::types::{self, BridgeError, CrossfaderCurve, EqBand, Result, StereoLevels};
use crate::{check_deck, Engine};

/// Highest cue slot index (slot 0 … 7).
const MAX_CUE_SLOT: u32 = types::CUE_SLOT_COUNT - 1;

impl Engine {
    // ----- Fader, crossfader and master gain -----------------------------

    /// Set the channel fader of a deck (0.0 = mute, 1.0 = unity).
    pub fn set_fader(&self, deck: u32, value: f32) {
        if check_deck(deck).is_err() {
            return;
        }
        ffi::set_fader(self.handle, deck, value.clamp(0.0, 1.0))
    }

    /// Set the crossfader position (0.0 = Deck A, 1.0 = Deck B).
    pub fn set_crossfader(&self, value: f32) {
        ffi::set_crossfader(self.handle, value.clamp(0.0, 1.0))
    }

    /// Select the curve the crossfader follows (MIXER-003).
    ///
    /// The engine ramps the change like every other continuous parameter, so
    /// switching the curve never clicks.
    pub fn set_crossfader_curve(&self, curve: CrossfaderCurve) -> Result<()> {
        ffi::set_crossfader_curve(self.handle, curve.code());
        Ok(())
    }

    /// The curve the crossfader follows.
    ///
    /// The engine starts with the equal-power curve.
    pub fn crossfader_curve(&self) -> CrossfaderCurve {
        CrossfaderCurve::from_code(ffi::get_crossfader_curve(self.handle))
    }

    /// Set the master output gain (0.0 = mute, 1.0 = unity).
    pub fn set_master_gain(&self, value: f32) {
        ffi::set_master_gain(self.handle, value.clamp(0.0, 1.5))
    }

    /// Set the gain of an individual stem on a deck.
    ///
    /// `stem` addresses the separated stems: 0 = vocals, 1 = drums,
    /// 2 = bass, 3 = other.
    pub fn set_stem_gain(&self, deck: u32, stem: u32, value: f32) {
        if check_deck(deck).is_err() {
            return;
        }
        if stem >= 4 {
            return;
        }
        ffi::set_stem_gain(self.handle, deck, stem, value.clamp(0.0, 1.5))
    }

    // ----- Equaliser -----------------------------------------------------

    /// Set the linear gain of one equaliser band of a deck.
    ///
    /// 1.0 is unity, 0.0 mutes the band.  The engine clamps the value to the
    /// range the equaliser accepts (up to +10 dB).
    pub fn set_eq(&self, deck: u32, band: EqBand, linear_gain: f32) -> Result<()> {
        check_deck(deck)?;
        let res = ffi::set_eq(self.handle, deck, band.index(), linear_gain);
        types::check_result(res)
    }

    /// Set the gain of one equaliser band in decibels.
    ///
    /// The engine clamps the value to −40 dB … +10 dB.
    pub fn set_eq_db(&self, deck: u32, band: EqBand, db: f32) -> Result<()> {
        check_deck(deck)?;
        let res = ffi::set_eq_db(self.handle, deck, band.index(), db);
        types::check_result(res)
    }

    /// Kill (mute) one equaliser band.
    ///
    /// A killed band is fully attenuated; releasing the kill restores the
    /// gain that was set before.
    pub fn set_eq_kill(&self, deck: u32, band: EqBand, kill: bool) -> Result<()> {
        check_deck(deck)?;
        let res = ffi::set_eq_kill(self.handle, deck, band.index(), kill);
        types::check_result(res)
    }

    // ----- Filter --------------------------------------------------------

    /// Set the channel filter of a deck.
    ///
    /// The value is bipolar: negative values sweep the low-pass down,
    /// positive values sweep the high-pass up, 0 bypasses the filter.
    pub fn set_filter(&self, deck: u32, bipolar_value: f32) -> Result<()> {
        check_deck(deck)?;
        let res = ffi::set_filter(self.handle, deck, bipolar_value);
        types::check_result(res)
    }

    /// Set the resonance (Q) of the filter sections of a deck (0.5 … 10).
    pub fn set_filter_resonance(&self, deck: u32, q: f32) -> Result<()> {
        check_deck(deck)?;
        let res = ffi::set_filter_resonance(self.handle, deck, q);
        types::check_result(res)
    }

    // ----- Channel trim --------------------------------------------------

    /// Set the channel trim of a deck.
    ///
    /// The trim is the gain of the whole channel: it sits in front of the
    /// equaliser, the channel filter and the DJ effects, so it scales the
    /// deck output and the pre-fader cue bus alike.  The engine ramps the
    /// change, so it does not click.
    ///
    /// The value is a linear gain; 1.0 is 0 dB.  Values outside the range
    /// the engine accepts (0.25 … 2.0) are clamped, not refused.
    ///
    /// Returns `BridgeError::InvalidArg` for a deck index that does not
    /// exist.
    pub fn set_trim(&self, deck: u32, linear_gain: f32) -> Result<()> {
        check_deck(deck)?;
        ffi::set_trim(self.handle, deck, linear_gain);
        Ok(())
    }

    /// Read the channel trim of a deck (1.0 = 0 dB).
    ///
    /// A deck index that does not exist reports the neutral trim (1.0).
    pub fn trim(&self, deck: u32) -> f32 {
        ffi::get_trim(self.handle, deck)
    }

    // ----- Smoothing -----------------------------------------------------

    /// Set the ramp time of every continuous parameter.
    ///
    /// The engine clamps the value to 0.1 ms … 100 ms; the default is 10 ms.
    pub fn set_smoothing_ms(&self, ms: f32) -> Result<()> {
        let res = ffi::set_smoothing_ms(self.handle, ms);
        types::check_result(res)
    }

    // ----- Panic mute ----------------------------------------------------

    /// Engage or release the panic mute.
    ///
    /// While engaged the master output is zeroed immediately; releasing it
    /// ramps the master gain back up, so neither transition clicks.
    pub fn set_panic_mute(&self, muted: bool) {
        ffi::set_panic_mute(self.handle, muted)
    }

    /// True while the panic mute is engaged.
    pub fn is_panic_muted(&self) -> bool {
        ffi::is_panic_muted(self.handle)
    }

    // ----- Level meters --------------------------------------------------

    /// Read the peak level of one deck (after equaliser, filter and fader).
    pub fn deck_levels(&self, deck: u32) -> Result<StereoLevels> {
        check_deck(deck)?;
        let (res, left, right) = ffi::deck_levels(self.handle, deck);
        types::check_result(res)?;
        Ok(StereoLevels { left, right })
    }

    /// Read the peak level of the master output
    /// (after crossfader, master gain, limiter and panic mute).
    pub fn master_levels(&self) -> Result<StereoLevels> {
        let (res, left, right) = ffi::master_levels(self.handle);
        types::check_result(res)?;
        Ok(StereoLevels { left, right })
    }

    // ----- Cue points ----------------------------------------------------

    /// Store a cue point in one of the eight slots of a deck.
    pub fn set_cue(&self, deck: u32, slot: u32, frame: u64) -> Result<()> {
        check_deck(deck)?;
        check_slot(slot)?;
        let res = ffi::set_cue(self.handle, deck, slot, frame);
        types::check_result(res)
    }

    /// Remove the cue point stored in a slot.
    pub fn clear_cue(&self, deck: u32, slot: u32) -> Result<()> {
        check_deck(deck)?;
        check_slot(slot)?;
        let res = ffi::clear_cue(self.handle, deck, slot);
        types::check_result(res)
    }

    /// Jump to the cue point stored in a slot.
    ///
    /// Returns `BridgeError::NotReady` when the slot holds no cue point.
    pub fn jump_to_cue(&self, deck: u32, slot: u32) -> Result<()> {
        check_deck(deck)?;
        check_slot(slot)?;
        let res = ffi::jump_to_cue(self.handle, deck, slot);
        types::check_result(res)
    }

    // ----- Loop region ---------------------------------------------------

    /// Set the loop region of a deck.
    ///
    /// The region is given in output frames.  While the loop is enabled the
    /// deck returns to the in-point when the out-point is reached.
    ///
    /// A region whose end is not after its start is refused with
    /// `BridgeError::InvalidArg`.
    pub fn set_loop(
        &self,
        deck: u32,
        start_frame: u64,
        end_frame: u64,
        enabled: bool,
    ) -> Result<()> {
        check_deck(deck)?;
        let res = ffi::set_loop(self.handle, deck, start_frame, end_frame, enabled);
        types::check_result(res)
    }

    /// Remove the loop region of a deck.
    pub fn clear_loop(&self, deck: u32) -> Result<()> {
        check_deck(deck)?;
        let res = ffi::clear_loop(self.handle, deck);
        types::check_result(res)
    }

    /// The active loop region of a deck.
    ///
    /// Returns the in-point and the out-point in output frames while the
    /// deck holds an active loop, and `None` when no loop is active — which
    /// is also the case right after the region was removed or released.
    ///
    /// A deck index that does not exist reports `None`.
    pub fn loop_region(&self, deck: u32) -> Option<(u64, u64)> {
        if check_deck(deck).is_err() {
            return None;
        }
        ffi::get_loop(self.handle, deck)
    }

    // ----- Diagnostics and offline rendering -----------------------------

    /// Number of times a deck could not deliver the requested audio because
    /// its buffer ran dry while playing (summed over both decks).
    pub fn underrun_count(&self) -> u64 {
        ffi::underrun_count(self.handle)
    }

    /// Render `num_frames` frames of the master output.
    ///
    /// The returned buffer is interleaved stereo (`[L, R, L, R, …]`) and has
    /// `num_frames * 2` elements.  The render uses the same chain as the
    /// realtime callback, so it reflects the real engine state.
    ///
    /// `num_frames` must not exceed `MAX_RENDER_FRAMES`.
    pub fn render_block(&self, num_frames: u32) -> Result<Vec<f32>> {
        if num_frames == 0 || num_frames > crate::MAX_RENDER_FRAMES {
            return Err(BridgeError::InvalidArg);
        }
        let mut buffer = vec![0.0f32; num_frames as usize * 2];
        self.render_block_into(&mut buffer, num_frames)?;
        Ok(buffer)
    }

    /// Render `num_frames` frames into a caller-owned interleaved buffer.
    ///
    /// The buffer must hold at least `num_frames * 2` samples.
    pub fn render_block_into(&self, buffer: &mut [f32], num_frames: u32) -> Result<()> {
        if num_frames == 0 || num_frames > crate::MAX_RENDER_FRAMES {
            return Err(BridgeError::InvalidArg);
        }
        if buffer.len() < num_frames as usize * 2 {
            return Err(BridgeError::InvalidArg);
        }
        let res = ffi::render_block(self.handle, buffer, num_frames);
        types::check_result(res)
    }
}

/// Validate a cue slot index.
fn check_slot(slot: u32) -> Result<()> {
    if slot > MAX_CUE_SLOT {
        return Err(BridgeError::InvalidArg);
    }
    Ok(())
}
