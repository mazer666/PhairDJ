// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/mixer_state.rs — the state of the mixer of the studio.
//!
//! The mixer holds the crossfader, the master gain, the cue bus and the
//! levels of the master output.  The state lives in its own file, so that
//! the type module of the studio stays readable in one go and the meter
//! of the master has a home of its own.

use phairdj_audio::StereoLevels;

/// The blend of the cue bus the mixer starts with.
///
/// Zero means that the headphones carry the cue signal only: the DJ
/// hears the deck that is cued and nothing else.
pub const DEFAULT_CUE_MIX: f32 = 0.0;

/// The gain of the cue bus the mixer starts with.
///
/// The cue bus is a monitor path, so it starts a little below unity:
/// the headphones must not be louder than the room.
pub const DEFAULT_CUE_GAIN: f32 = 0.8;

/// The largest gain the cue bus can have.
pub const MAX_CUE_GAIN: f32 = 1.5;

/// What the mixer strip of a deck shows.
///
/// The strip of a deck either shows the three bands of the equaliser or
/// the four separated stems; the mode is a property of the deck, so
/// both decks can show different things at the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerMode {
    /// The equaliser of the deck.
    Eq,
    /// The separated stems of the deck.
    Stems,
}

// ---------------------------------------------------------------------------
// Mixer
// ---------------------------------------------------------------------------

/// The state of the mixer.
#[derive(Debug, Clone)]
pub struct MixerState {
    /// The crossfader position, 0.0 = deck A, 1.0 = deck B.
    pub crossfader: f32,
    /// The master gain, 0.0 … 1.0.
    pub master_gain: f32,
    /// True while the panic mute is engaged.
    pub panic_mute: bool,
    /// The peak levels of the master output.
    pub master_levels: StereoLevels,
    /// The peak the master output held, as a linear amplitude.
    ///
    /// The value is the loudest peak the meter has seen since the last
    /// time the signal fell below it.  The peak is kept for a moment and
    /// then falls slowly, so that a short transient stays visible.
    pub master_peak_hold: f32,
    /// The number of seconds the held peak has been held.
    pub master_peak_hold_age: f32,
    /// The blend of the cue bus, 0.0 = cue only, 1.0 = master only.
    ///
    /// The value is the position of the "CUE MIX" fader of the mixer:
    /// it mixes what the headphones carry between the cued decks and
    /// the master output.
    pub cue_mix: f32,
    /// The gain of the cue bus, 0.0 … 1.5.
    ///
    /// The value is the position of the "CUE GAIN" fader of the mixer.
    pub cue_gain: f32,
}

impl MixerState {
    /// A mixer in its neutral state.
    pub(super) fn new() -> Self {
        Self {
            crossfader: 0.5,
            master_gain: 1.0,
            panic_mute: false,
            master_levels: StereoLevels::SILENT,
            master_peak_hold: 0.0,
            master_peak_hold_age: 0.0,
            cue_mix: DEFAULT_CUE_MIX,
            cue_gain: DEFAULT_CUE_GAIN,
        }
    }
}
