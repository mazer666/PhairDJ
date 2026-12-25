// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/phase_zoom.rs — the zoom of the phase waveform strip.
//!
//! The strip of the phase waveform shows the two decks around their
//! playhead.  The user can zoom it: a wide window shows the beats
//! that are coming, a tight one shows the transient under the
//! playhead.
//!
//! The factor lives in the state of the studio, because the factor is
//! a fact about the session and not about a single deck.  The
//! arithmetic of the window lives in
//! [`crate::phase_waveform::zoom`], so that the strip and the interface
//! cannot disagree about how wide the window is.  The levels and the
//! bounds live in `phairdj_core::config::phase_zoom`, so that the
//! setting of the user and the strip share one source of truth.

use super::DjState;
use crate::phase_waveform::zoom::{clamp_zoom_factor, zoom_in, zoom_out};

impl DjState {
    /// The zoom factor of the phase waveform strip.
    ///
    /// The factor is one of the shipped levels; it starts at 1x.
    pub fn phase_zoom_factor(&self) -> f32 {
        self.phase_zoom_factor
    }

    /// Set the zoom factor of the phase waveform strip.
    ///
    /// The factor comes from the settings of the user at the start of
    /// the studio; a value that is not one of the shipped levels is
    /// pulled to the nearest one.
    pub fn set_phase_zoom_factor(&mut self, zoom_factor: f32) {
        self.phase_zoom_factor = clamp_zoom_factor(zoom_factor);
    }

    /// The phase waveform strip was zoomed in.
    ///
    /// The tightest level is the end of the road: the factor stays
    /// there instead of running past it.
    pub fn zoom_phase_waveform_in(&mut self) {
        self.phase_zoom_factor = zoom_in(self.phase_zoom_factor);
    }

    /// The phase waveform strip was zoomed out.
    ///
    /// The widest level is the end of the road: the factor stays
    /// there instead of running past it.
    pub fn zoom_phase_waveform_out(&mut self) {
        self.phase_zoom_factor = zoom_out(self.phase_zoom_factor);
    }
}
