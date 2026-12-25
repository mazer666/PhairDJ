// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/readback_support.rs — the helpers the tests of the read-back share.
//!
//! The helpers live in their own module, so that the tests of the
//! read-back can be split over two files without writing the same
//! helpers twice.

use phairdj_audio::{DeckMixerState, StereoLevels};

use super::readback::{DeckTelemetry, EngineSnapshot};
use super::{filter::DEFAULT_FILTER_RESONANCE, DjState};

/// The sample rate the tests of the read-back use.
pub const RATE: u32 = 44_100;

/// The linear gain that corresponds to +10 dB.
pub const TEN_DB_LINEAR: f32 = 3.162_277_7;

/// A studio without an engine.
pub fn headless() -> DjState {
    DjState::without_engine()
}

/// The truth of an engine that runs.
pub fn running() -> EngineSnapshot {
    let mut snapshot = EngineSnapshot::absent();

    snapshot.engine_present = true;
    snapshot.engine_running = true;
    snapshot.sample_rate = RATE;

    snapshot
}

/// The truth of one deck of the snapshot.
pub fn deck(
    position_frames: u64,
    playing: bool,
    levels: StereoLevels,
    loop_region: Option<(u64, u64)>,
    slip_enabled: bool,
    slip_frame: u64,
) -> DeckTelemetry {
    DeckTelemetry {
        position_frames,
        playing,
        levels,
        loop_region,
        slip_enabled,
        slip_frame,
        mixer: None,
        jog_bend: 1.0,
        vinyl_braking: false,
    }
}

/// The mixer strip of a deck that stands at the neutral values.
pub fn neutral_mixer() -> DeckMixerState {
    DeckMixerState {
        eq_low: 1.0,
        eq_mid: 1.0,
        eq_high: 1.0,
        trim: 1.0,
        fader: 1.0,
        filter: 0.0,
        filter_resonance: DEFAULT_FILTER_RESONANCE,
        filter_cutoff_hz: 0.0,
        fx_echo_wet: 0.0,
        fx_reverb_wet: 0.0,
        fx_flanger_wet: 0.0,
        fx_phaser_wet: 0.0,
        fx_mix: 0.0,
    }
}
