// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phase_waveform/zoom.rs — the zoom levels of the phase strip.
//!
//! The levels, the bounds and the arithmetic of the window live in
//! `phairdj_core::config::phase_zoom`, so that the settings of the user,
//! the strip and the studio cannot disagree about the zoom.  This module
//! re-exports the part of it that the shell uses, under the name the
//! shell uses.

pub use phairdj_core::config::phase_zoom::{
    clamp_zoom_factor, zoom_in, zoom_label, zoom_out, zoom_window_seconds, PHASE_ZOOM_BASE_SECONDS,
    PHASE_ZOOM_DEFAULT,
};
