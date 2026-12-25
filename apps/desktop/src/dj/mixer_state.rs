// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/mixer_state.rs — the state of the mixer of the studio.
//!
//! The mixer holds the crossfader, the master gain, the cue bus and the
//! levels of the master output.  The state lives in its own file, so that
//! the type module of the studio stays readable in one go and the meter
//! of the master has a home of its own.

use phairdj_audio::{CrossfaderCurve, StereoLevels};
use phairdj_core::config::{
    MeterSettings, MIXER_CUE_GAIN_DEFAULT, MIXER_CUE_GAIN_MAX, MIXER_CUE_MIX_DEFAULT,
};

/// The blend of the cue bus the mixer starts with.
///
/// Zero means that the headphones carry the cue signal only: the DJ
/// hears the deck that is cued and nothing else.
///
/// The value comes from the settings of the configuration, so that it
/// exists in exactly one place.
pub const DEFAULT_CUE_MIX: f32 = MIXER_CUE_MIX_DEFAULT as f32;

/// The gain of the cue bus the mixer starts with.
///
/// The cue bus is a monitor path, so it starts a little below unity:
/// the headphones must not be louder than the room.
///
/// The value comes from the settings of the configuration, so that it
/// exists in exactly one place.
pub const DEFAULT_CUE_GAIN: f32 = MIXER_CUE_GAIN_DEFAULT as f32;

/// The largest gain the cue bus can have.
///
/// The bound comes from the settings of the configuration: the engine
/// knows the same limit.
pub const MAX_CUE_GAIN: f32 = MIXER_CUE_GAIN_MAX as f32;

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
    /// The curve the crossfader follows (MIXER-003).
    ///
    /// The mixer owns the crossfader, so it owns the curve that shapes
    /// its blend as well.  The value is the truth of the engine, read
    /// back with the rest of the mixer; a studio without an engine keeps
    /// the curve it holds.
    pub crossfader_curve: CrossfaderCurve,
    /// The master gain, 0.0 … 1.0.
    pub master_gain: f32,
    /// True while the panic mute is engaged.
    pub panic_mute: bool,
    /// The peak levels of the master output.
    pub master_levels: StereoLevels,
    /// The peak each channel of the master output held, as a linear
    /// amplitude.
    ///
    /// The first entry belongs to the left channel, the second one to
    /// the right channel.  The value of an entry is the loudest peak
    /// that channel has seen since the last time its signal fell below
    /// it.  The two channels hold their peak apart: a peak in the left
    /// channel never lifts the marker of the right one, and a quiet
    /// left channel never lets the peak of the right channel fall.
    pub master_peak_hold: [f32; 2],
    /// The number of seconds the held peak of each channel has been
    /// held.
    ///
    /// The first entry belongs to the left channel, the second one to
    /// the right channel.
    pub master_peak_hold_age: [f32; 2],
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
    /// True while the cue bus is split.
    ///
    /// Released (the default): the headphones carry the normal blend of
    /// the cue signal and the master signal on both channels.
    ///
    /// Engaged: the left channel of the headphones carries the cue bus
    /// and the right channel carries the master bus, so that the DJ can
    /// hear the cued deck and the room at the same time.
    ///
    /// The value is the truth of the engine, read back with the rest of
    /// the mixer; a studio without an engine keeps the switch it holds.
    pub cue_split_enabled: bool,
    /// The settings of the level meter of the master.
    ///
    /// They come from the settings of the user: the floor of the scale,
    /// the threshold of the limiter, the time of the peak hold and the
    /// time of the clip latch.  The studio carries no second copy of
    /// them.
    pub meter: MeterSettings,
    /// The number of seconds the clip of a channel of the master stays
    /// visible.
    ///
    /// The first entry belongs to the left channel, the second one to
    /// the right channel.  The value is zero when no clip is latched.
    /// While the channel clips it stands at the full latch time; after
    /// the channel is quiet again it falls until it reaches zero.  The
    /// two channels hold their latch apart: a clip in the left channel
    /// never keeps the badge of the right one lit.
    pub clip_latch_remaining: [f32; 2],
    /// The number of clips a channel of the master had since the last
    /// reset.
    ///
    /// The first entry belongs to the left channel, the second one to the
    /// right channel.  One clip is one passage over full scale of that
    /// channel, not one tick of the studio: a peak that lasts ten ticks
    /// is one clip.
    pub clip_events: [u32; 2],
    /// True while a channel of the master is clipping right now.
    ///
    /// The first entry belongs to the left channel, the second one to the
    /// right channel.  The flag separates two clips that follow each
    /// other on the same channel: the second one is only counted when
    /// that channel was quiet in between.
    pub clip_active: [bool; 2],
    /// The number of seconds the clip of each channel of a deck stays
    /// visible.
    ///
    /// The first entry belongs to deck A, the second one to deck B; the
    /// inner pair belongs to the left channel and to the right channel
    /// of the deck.  The latch works like the latch of the master
    /// output: it keeps a clip of the channel visible for the time the
    /// user configured.  The two channels of a deck hold their latch
    /// apart: a clip in the left channel never keeps the badge of the
    /// right one lit.
    pub channel_clip_latch: [[f32; 2]; 2],
    /// The number of clips each channel of a deck had since the last
    /// reset.
    ///
    /// The first entry belongs to deck A, the second one to deck B; the
    /// inner pair belongs to the left channel and to the right channel
    /// of the deck.  One clip is one passage over full scale of that
    /// channel, not one tick of the studio.
    pub channel_clip_events: [[u32; 2]; 2],
    /// True while a channel of a deck is clipping right now.
    ///
    /// The first entry belongs to deck A, the second one to deck B; the
    /// inner pair belongs to the left channel and to the right channel
    /// of the deck.  The flag separates two clips that follow each
    /// other on the same channel, exactly like `clip_active` does for
    /// the master output.
    pub channel_clip_active: [[bool; 2]; 2],
    /// The peak each channel holds, as a linear amplitude.
    ///
    /// The first entry belongs to deck A, the second one to deck B; the
    /// inner pair belongs to the left and to the right channel of the
    /// deck.  The two channels hold their peak apart: a peak in the
    /// left channel never lifts the marker of the right one, and a
    /// quiet left channel never lets the peak of the right channel
    /// fall.
    pub channel_peak_hold: [[f32; 2]; 2],
    /// The number of seconds the held peak of each channel has been held.
    ///
    /// The first entry belongs to deck A, the second one to deck B; the
    /// inner pair belongs to the left and to the right channel of the
    /// deck.
    pub channel_peak_hold_age: [[f32; 2]; 2],
}

impl MixerState {
    /// A mixer in its neutral state.
    ///
    /// The meter starts with the shipped defaults; the start-up of the
    /// application replaces them with the settings of the user.
    pub(super) fn new() -> Self {
        Self {
            crossfader: 0.5,
            // The curve of the crossfader starts as the one of the
            // engine: the equal-power blend (MIXER-003).
            crossfader_curve: CrossfaderCurve::default(),
            master_gain: 1.0,
            panic_mute: false,
            master_levels: StereoLevels::SILENT,
            master_peak_hold: [0.0; 2],
            master_peak_hold_age: [0.0; 2],
            cue_mix: DEFAULT_CUE_MIX,
            cue_gain: DEFAULT_CUE_GAIN,
            // The cue bus is not split at the start: the headphones
            // carry the normal blend of the cue signal and the master
            // signal.
            cue_split_enabled: false,
            meter: MeterSettings::default(),
            clip_latch_remaining: [0.0; 2],
            clip_events: [0; 2],
            clip_active: [false; 2],
            channel_clip_latch: [[0.0; 2]; 2],
            channel_clip_events: [[0; 2]; 2],
            channel_clip_active: [[false; 2]; 2],
            channel_peak_hold: [[0.0; 2]; 2],
            channel_peak_hold_age: [[0.0; 2]; 2],
        }
    }
}
