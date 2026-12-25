// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/types.rs — the values the studio hands around.
//!
//! The types live in their own file so that the state module stays
//! readable.  Every type here is plain data: the state of a deck, the
//! state of the mixer and the track that is loaded onto a deck.

use std::path::PathBuf;

use phairdj_audio::{StereoLevels, WaveformPeaks};
use phairdj_core::TrackId;
use phairdj_lyrics::Lyrics;

use super::filter::DEFAULT_FILTER_RESONANCE;
use super::fx::{
    EchoDivision, FxSlot, DEFAULT_ECHO_FEEDBACK, DEFAULT_REVERB_DECAY, ECHO_FALLBACK_DELAY_MS,
};
use super::fx_modulation::{
    DEFAULT_MODULATION_DEPTH, DEFAULT_MODULATION_FEEDBACK, DEFAULT_MODULATION_RATE_HZ,
};
use super::hot_cue_state::HotCueMeta;
use super::loudness::LoudnessMeasurement;
use super::mixer_state::MixerMode;
use super::trim::DEFAULT_TRIM;
use phairdj_core::config::pitch_range::{sanitize_pitch_range, DEFAULT_PITCH_RANGE_PCT};

use super::{DECK_A, DECK_B, TEMPO_MAX, TEMPO_MIN};
use phairdj_core::config::TIME_REMAINING_BY_DEFAULT;

// ---------------------------------------------------------------------------
// The shape of a deck
// ---------------------------------------------------------------------------

/// The notice the deck shows when no local lyrics were found (LYR-002).
pub const NO_LOCAL_LYRICS_NOTICE: &str = "No local lyrics (.lrc / .txt) found";

/// The number of hot cue pads of a deck.
///
/// The pads are numbered from zero to seven; the pad of the number zero
/// is the first pad of the interface.  The engine holds eight cue points
/// per deck, so the eight pads have a slot of their own each.
///
/// The number comes from the library, which is the layer that stores
/// the cue points: the studio and the library cannot disagree about the
/// number of the pads.
pub const HOT_CUE_SLOTS: usize = phairdj_library::HOT_CUE_SLOTS as usize;

/// The number of separated stems of a deck.
///
/// The stems are addressed in the order of the engine: 0 = vocals,
/// 1 = drums, 2 = bass, 3 = other.
pub const STEM_COUNT: usize = 4;

/// The names of the separated stems, in the order of the engine.
pub const STEM_NAMES: [&str; STEM_COUNT] = ["VOCALS", "DRUMS", "BASS", "OTHER"];

/// The sizes of the auto loop, in beats.
///
/// The loop of a deck is as long as one of these sizes; the size the
/// deck starts with is [`DEFAULT_LOOP_BEATS`].
pub const LOOP_BEAT_SIZES: [u32; 4] = [1, 2, 4, 8];

/// The size of the auto loop a deck starts with.
pub const DEFAULT_LOOP_BEATS: u32 = 4;

/// The notice that tells the user that a deck has no separated stems.
///
/// The stems are separated in the background; until the separation is
/// done the interface says so instead of showing a fader that does
/// nothing.
pub const NO_STEMS_NOTICE: &str = "No separated stems yet";

// ---------------------------------------------------------------------------
// Deck
// ---------------------------------------------------------------------------

/// The state of one deck.
///
/// The deck holds the track, the transport, the tempo, the cue points,
/// the loop and the mixer strip.  Every value here is the truth about
/// what the interface asked the engine to do.
#[derive(Debug, Clone)]
pub struct DeckState {
    /// The index of the deck: 0 = deck A, 1 = deck B.
    pub index: u32,
    /// The file on the deck.
    pub path: Option<PathBuf>,
    /// The library track on the deck, when it comes from the library.
    pub track_id: Option<TrackId>,
    /// The hash of the content of the file on the deck.
    ///
    /// The hash tells the studio whether the cached waveform still
    /// belongs to the file that is on the deck: a file that changed
    /// invalidates the cache on its own.
    pub content_hash: Option<String>,
    /// The title of the track.
    pub title: String,
    /// The artist of the track.
    pub artist: String,
    /// True while the deck plays.
    pub playing: bool,
    /// The playhead in frames.
    pub position_frames: u64,
    /// The length of the track in frames.
    pub total_frames: u64,
    /// The tempo of the track, 0.0 when it is unknown.
    pub bpm: f32,
    /// The key of the track, when the library knows it.
    ///
    /// The key is the text of the library: a standard key ("Am") or a
    /// code of the Camelot wheel ("8A").  The deck shows the badge of
    /// the wheel and the library uses the key to mark the tracks that
    /// fit harmonically to it.
    pub key: Option<String>,
    /// The frame of the first beat of the beatgrid.
    ///
    /// The frame counts in the sample rate of the grid, not in the
    /// sample rate of the engine; `sample_rate` names that rate.
    pub first_beat_frame: Option<u64>,
    /// The sample rate the beatgrid refers to.
    pub sample_rate: u32,
    /// True when the detector trusted its own tempo estimate.
    pub beatgrid_reliable: bool,
    /// The playback speed, 1.0 = normal.
    pub tempo_ratio: f32,
    /// The jog bend of the deck, 1.0 = the normal speed.
    ///
    /// The bend sits next to the tempo ratio and does not touch it: the
    /// tempo slider of the user keeps its value while the platter is
    /// bent, and the deck plays at the speed of the slider again when
    /// the hand leaves the platter.
    pub jog_bend: f32,
    /// True while the vinyl brake of the deck runs.
    ///
    /// The engine owns the brake: it says whether the ramp still runs,
    /// so that the studio shows the brake only while it is real.
    pub vinyl_braking: bool,
    /// The ticks the bend of the deck is still held for.
    ///
    /// The bend belongs to the hand on the platter: when the messages
    /// of the interface stop, the deck goes back to the normal speed.
    pub jog_hold_ticks: u8,
    /// The peaks of the waveform, when the analysis is done.
    pub peaks: Option<WaveformPeaks>,
    /// The number of the load of the deck.
    ///
    /// The number grows with every track that is loaded onto the deck.
    /// A measurement that was started for an older number belongs to a
    /// track that was replaced and is dropped.
    pub load_generation: u64,
    /// The channel fader, 0.0 … 1.0.
    pub fader: f32,
    /// The channel trim in front of the fader, 0.25 … 2.0.
    ///
    /// The trim is a linear gain: 1.0 is 0 dB.  It is the level the
    /// DJ sets when one track is too loud or too quiet for the room;
    /// it stays as it is when a new track is loaded, exactly like the
    /// equaliser and the fader of the channel.
    pub trim: f32,
    /// The gain of the low band, 0.0 … 2.0.
    pub eq_low: f32,
    /// The gain of the mid band, 0.0 … 2.0.
    pub eq_mid: f32,
    /// The gain of the high band, 0.0 … 2.0.
    pub eq_high: f32,
    /// Which band of the equaliser is killed.
    pub eq_kill: [bool; 3],
    /// The bipolar filter, −1.0 … 1.0.
    pub filter: f32,
    /// The resonance (Q) of the filter, 0.5 … 10.0.
    ///
    /// The resonance says how much the filter rings around its corner
    /// frequency; a deck starts with the Butterworth value, the
    /// resonance of a filter that does not ring at all (MIXER-002).
    pub filter_resonance: f32,
    /// The corner frequency of the filter of the deck, in Hz.
    ///
    /// The engine owns the curve of the filter and reports the corner
    /// frequency it really uses; the readout of the filter formats that
    /// number, so the interface holds no second copy of the curve.
    ///
    /// `None` means that there is no engine to ask: the studio knows
    /// the sweep of the filter, but not the frequency it stands for.
    /// A frequency of zero means that the engine bypasses the filter.
    pub filter_cutoff_hz: Option<f32>,
    /// The cue point of the deck, when one is set.
    pub cue_frame: Option<u64>,
    /// True while the deck feeds the headphone cue bus.
    ///
    /// A cued deck is heard in the headphones before its channel
    /// fader, so the DJ can search for the next track without the
    /// room hearing it (AUDIO-009).
    pub cue_enabled: bool,
    /// The hot cue points of the deck, one per pad.
    ///
    /// A pad without a cue point holds `None`; the first pad of the
    /// interface is the pad with the number zero.
    pub hot_cues: [Option<u64>; HOT_CUE_SLOTS],
    /// The names and the colours the user gave to the hot cue pads.
    ///
    /// A pad without a name keeps the number of its slot; a pad without
    /// a chosen colour keeps the colour of its slot.
    pub hot_cue_meta: HotCueMeta,
    /// True while the loop region is active.
    pub loop_enabled: bool,
    /// The region of the loop that runs, in frames.
    ///
    /// The region is the pair of the frame the loop starts at and the
    /// frame it ends at; it is remembered when the loop is placed, so
    /// that the interface can show the region even when the deck runs
    /// inside of it.  A deck without a running loop holds no region.
    pub loop_region: Option<(u64, u64)>,
    /// The size of the auto loop in beats.
    pub loop_beats: u32,
    /// True while the slip mode of the deck is engaged.
    pub slip_enabled: bool,
    /// The hidden playhead of the slip mode, in frames.
    pub slip_frame: u64,
    /// The size of the running beat-roll in beats, when one runs.
    pub beat_roll_beats: Option<f32>,
    /// True when the slip mode was engaged before the beat-roll.
    pub slip_before_roll: bool,
    /// The gain of every separated stem, 0.0 … 1.5.
    pub stem_gains: [f32; STEM_COUNT],
    /// Which separated stem is muted.
    pub stem_mutes: [bool; STEM_COUNT],
    /// True when the deck really plays separated stems.
    ///
    /// The flag is only true when the stems of the track were loaded
    /// into the engine, or when the studio runs without an engine at
    /// all.  A deck without stems must not show a live stem fader: the
    /// interface would promise a control that cannot change the sound
    /// (QA-003).
    pub has_stems: bool,
    /// True while the separation of the track of the deck is running.
    ///
    /// The separation runs in the background; the deck stays playable.
    pub stems_separating: bool,
    /// The notice about the stems of the deck, when there is one; the
    /// notice names the reason why the separation failed.
    pub stems_notice: Option<String>,
    /// The range of the tempo fader in percent, 8.0 = ±8 %.
    ///
    /// The range decides how much the tempo fader moves around the
    /// normal speed: a narrow range gives the fine beatmatching.
    pub pitch_range_pct: f32,
    /// What the mixer strip of the deck shows.
    pub mixer_mode: MixerMode,
    /// True while the deck shows the time that is left on its track.
    ///
    /// The remaining time is the default: a DJ needs to know how long
    /// the track still lasts.  The readout is a button, and a click
    /// switches it to the elapsed time.
    pub time_remaining_mode: bool,
    /// The peak levels of the deck.
    pub levels: StereoLevels,
    /// The share of the stereo echo that is added to the dry signal,
    /// 0.0 … 1.0.
    pub echo_wet: f32,
    /// The feedback of the stereo echo, 0.0 … 0.9.
    pub echo_feedback: f32,
    /// The beat division the stereo echo is locked to.
    pub echo_division: EchoDivision,
    /// The delay of the stereo echo in milliseconds.
    ///
    /// The value follows the tempo of the deck and the beat division of
    /// the echo; it is the delay the engine plays with.
    pub echo_delay_ms: f32,
    /// The share of the stereo reverb that is added to the dry signal,
    /// 0.0 … 1.0.
    pub reverb_wet: f32,
    /// The decay of the stereo reverb, 0.0 … 0.95.
    pub reverb_decay: f32,
    /// The wet/dry mix of the effect rack of the deck, 0.0 … 1.0.
    ///
    /// The mix scales the wet share of both effects: at zero the deck
    /// is dry, at one the effects are as wet as their own wet mix says.
    pub fx_mix: f32,
    /// The share of the stereo flanger that is added to the dry signal,
    /// 0.0 … 1.0.
    pub flanger_wet: f32,
    /// The rate of the modulation LFO of the flanger, in hertz.
    pub flanger_rate_hz: f32,
    /// The depth of the modulation of the flanger, 0.0 … 1.0.
    pub flanger_depth: f32,
    /// The feedback of the delay line of the flanger, 0.0 … 0.9.
    pub flanger_feedback: f32,
    /// The share of the stereo phaser that is added to the dry signal,
    /// 0.0 … 1.0.
    pub phaser_wet: f32,
    /// The rate of the modulation LFO of the phaser, in hertz.
    pub phaser_rate_hz: f32,
    /// The depth of the modulation of the phaser, 0.0 … 1.0.
    pub phaser_depth: f32,
    /// The feedback of the cascade of the phaser, 0.0 … 0.9.
    pub phaser_feedback: f32,
    /// The effect of the rack the interface shows.
    ///
    /// The rack carries four effects; the slot says which of them the
    /// controls below the pills belong to.
    pub selected_fx_slot: FxSlot,
    /// True while the effect panel of the deck is open.
    pub fx_expanded: bool,
    /// True while the key lock of the deck is engaged (DECK-006).
    ///
    /// A deck with the key lock released plays vinyl-style: the tempo
    /// fader changes the speed and the pitch together.  A deck with the
    /// key lock engaged changes the tempo only and keeps the musical key
    /// of the track as far as the time-stretcher permits.  The lock is
    /// released when a new track is loaded onto the deck, because the
    /// key of the new track is not the key of the old one.
    pub key_lock: bool,
    /// True while the quantize mode of the deck is engaged.
    pub quantize_enabled: bool,
    /// The lyrics of the track on the deck, when they were resolved.
    ///
    /// The lyrics come from the machine of the user: the sidecar file
    /// next to the track or the entry of the local cache (LYR-001).
    pub lyrics: Option<Lyrics>,
    /// The notice about the lyrics of the deck, when there is one.
    ///
    /// The notice tells the user that no local lyrics were found, or
    /// why the resolution failed (LYR-002).
    pub lyrics_notice: Option<String>,
    /// The moments the user tapped the tempo button, in milliseconds.
    ///
    /// The list holds the taps of the user that are still in reach: the
    /// oldest tap falls out of the list when there are more taps than
    /// the studio keeps.
    pub tap_timestamps_ms: Vec<u64>,
    /// True while the deck is locked to the other deck (DECK-005).
    ///
    /// A locked deck follows the tempo of the other deck: every change
    /// of the tempo of the other deck is answered with a new tempo of
    /// this deck, so the two decks stay in the same tempo.  The lock is
    /// released when the user takes the tempo of the deck over: a moved
    /// tempo fader, a reset tempo and a new track on the deck all
    /// release it.
    pub sync_locked: bool,
    /// The loudness of the track on the deck, when it was measured.
    ///
    /// The measurement comes from the analysis of the track; the auto
    /// gain brings it to the target loudness of the user.
    pub loudness: LoudnessMeasurement,
}

impl DeckState {
    /// An empty deck with the default range of the tempo fader.
    #[allow(dead_code)]
    pub(super) fn new(index: u32) -> Self {
        Self::with_pitch_range(index, DEFAULT_PITCH_RANGE_PCT)
    }

    /// An empty deck with a given range of the tempo fader.
    pub(super) fn with_pitch_range(index: u32, pitch_range_pct: f32) -> Self {
        Self {
            index,
            path: None,
            track_id: None,
            content_hash: None,
            title: String::new(),
            artist: String::new(),
            playing: false,
            position_frames: 0,
            total_frames: 0,
            bpm: 0.0,
            first_beat_frame: None,
            sample_rate: 0,
            beatgrid_reliable: false,
            tempo_ratio: 1.0,
            jog_bend: 1.0,
            vinyl_braking: false,
            jog_hold_ticks: 0,
            peaks: None,
            load_generation: 0,
            fader: 1.0,
            trim: DEFAULT_TRIM,
            eq_low: 1.0,
            eq_mid: 1.0,
            eq_high: 1.0,
            eq_kill: [false; 3],
            filter: 0.0,
            filter_resonance: DEFAULT_FILTER_RESONANCE,
            filter_cutoff_hz: None,
            cue_frame: None,
            cue_enabled: false,
            key: None,
            hot_cues: [None; HOT_CUE_SLOTS],
            hot_cue_meta: HotCueMeta::default(),
            loop_enabled: false,
            loop_region: None,
            loop_beats: DEFAULT_LOOP_BEATS,
            slip_enabled: false,
            slip_frame: 0,
            beat_roll_beats: None,
            slip_before_roll: false,
            stem_gains: [1.0; STEM_COUNT],
            stem_mutes: [false; STEM_COUNT],
            has_stems: false,
            stems_separating: false,
            stems_notice: None,
            pitch_range_pct: sanitize_pitch_range(pitch_range_pct),
            mixer_mode: MixerMode::Eq,
            time_remaining_mode: TIME_REMAINING_BY_DEFAULT,
            levels: StereoLevels::SILENT,
            echo_wet: 0.0,
            echo_feedback: DEFAULT_ECHO_FEEDBACK,
            echo_division: EchoDivision::Quarter,
            echo_delay_ms: ECHO_FALLBACK_DELAY_MS,
            reverb_wet: 0.0,
            reverb_decay: DEFAULT_REVERB_DECAY,
            fx_mix: 1.0,
            flanger_wet: 0.0,
            flanger_rate_hz: DEFAULT_MODULATION_RATE_HZ,
            flanger_depth: DEFAULT_MODULATION_DEPTH,
            flanger_feedback: DEFAULT_MODULATION_FEEDBACK,
            phaser_wet: 0.0,
            phaser_rate_hz: DEFAULT_MODULATION_RATE_HZ,
            phaser_depth: DEFAULT_MODULATION_DEPTH,
            phaser_feedback: DEFAULT_MODULATION_FEEDBACK,
            selected_fx_slot: FxSlot::Echo,
            fx_expanded: false,
            key_lock: false,
            quantize_enabled: super::quantize::QUANTIZE_ENABLED_BY_DEFAULT,
            tap_timestamps_ms: Vec::new(),
            sync_locked: false,
            lyrics: None,
            lyrics_notice: None,
            loudness: LoudnessMeasurement::none(),
        }
    }

    /// The lyrics of the track on the deck, when they were resolved.
    pub fn lyrics(&self) -> Option<&Lyrics> {
        self.lyrics.as_ref()
    }

    /// The notice about the lyrics of the deck, when there is one.
    pub fn lyrics_notice(&self) -> Option<&str> {
        self.lyrics_notice.as_deref()
    }

    /// The name of the deck, as the interface shows it.
    pub fn label(&self) -> &'static str {
        match self.index {
            DECK_A => "DECK A",
            DECK_B => "DECK B",
            _ => "DECK",
        }
    }

    /// True when a track is on the deck.
    pub fn is_loaded(&self) -> bool {
        self.path.is_some()
    }

    /// The gain of one equaliser band.
    pub fn eq_gain(&self, band: u32) -> f32 {
        match band {
            0 => self.eq_low,
            1 => self.eq_mid,
            _ => self.eq_high,
        }
    }

    /// The hot cue point of a pad, when the pad holds one.
    pub fn hot_cue(&self, slot: usize) -> Option<u64> {
        self.hot_cues.get(slot).copied().flatten()
    }

    /// True when the pad holds a cue point.
    pub fn has_hot_cue(&self, slot: usize) -> bool {
        self.hot_cue(slot).is_some()
    }

    /// The gain of a separated stem.
    pub fn stem_gain(&self, stem: usize) -> f32 {
        self.stem_gains.get(stem).copied().unwrap_or(1.0)
    }

    /// True when a separated stem is muted.
    pub fn is_stem_muted(&self, stem: usize) -> bool {
        self.stem_mutes.get(stem).copied().unwrap_or(false)
    }

    /// The gain a separated stem is played with.
    ///
    /// A muted stem is played with the gain zero, whatever the fader of
    /// the stem says.
    pub fn effective_stem_gain(&self, stem: usize) -> f32 {
        if self.is_stem_muted(stem) {
            0.0
        } else {
            self.stem_gain(stem)
        }
    }

    /// True when the loop of the deck is active in the given size.
    pub fn loop_is_active_at(&self, beats: u32) -> bool {
        self.loop_enabled && self.loop_beats == beats
    }

    /// True when an effect of the deck is audible.
    ///
    /// The chip of the interface wears the accent of the deck while an
    /// effect is playing, so the DJ sees at a glance that the deck is
    /// not dry.  A rack whose mix stands at zero is dry, whatever the
    /// wet mixes of the effects say.
    pub fn fx_is_active(&self) -> bool {
        self.fx_mix > 0.0
            && (self.echo_wet > 0.0
                || self.reverb_wet > 0.0
                || self.flanger_wet > 0.0
                || self.phaser_wet > 0.0)
    }

    /// The wet share an effect of the deck really plays with.
    ///
    /// The wet mix of the effect is scaled by the mix of the rack: at
    /// zero the deck is dry, at one the effect is as wet as it says.
    pub fn fx_wet(&self, wet: f32) -> f32 {
        wet * self.fx_mix
    }

    /// The position in seconds.
    pub fn position_seconds(&self, sample_rate: u32) -> f32 {
        if sample_rate == 0 {
            return 0.0;
        }
        self.position_frames as f32 / sample_rate as f32
    }

    /// The length in seconds.
    pub fn total_seconds(&self, sample_rate: u32) -> f32 {
        if sample_rate == 0 {
            return 0.0;
        }
        self.total_frames as f32 / sample_rate as f32
    }

    // -----------------------------------------------------------------------
    // The tempo fader
    // -----------------------------------------------------------------------

    /// The bounds of the tempo fader of the deck.
    ///
    /// The fader covers the pitch range around the normal speed: a
    /// range of ±4 % gives the bounds 0.96 and 1.04.  The bounds never
    /// leave the range the engine accepts.
    pub fn fader_bounds(&self) -> (f32, f32) {
        let half = (self.pitch_range_pct / 100.0).clamp(0.0, 1.0);
        ((1.0 - half).max(TEMPO_MIN), (1.0 + half).min(TEMPO_MAX))
    }

    /// The position the tempo fader shows for the playback speed.
    ///
    /// A speed that lies outside of the pitch range is shown at the end
    /// of the fader; the studio says so next to the fader, so the
    /// interface never shows a wrong position.
    pub fn fader_position(&self) -> f32 {
        let (min, max) = self.fader_bounds();
        self.tempo_ratio.clamp(min, max)
    }

    /// True when the playback speed lies outside of the pitch range.
    pub fn is_outside_pitch_range(&self) -> bool {
        let (min, max) = self.fader_bounds();
        self.tempo_ratio < min || self.tempo_ratio > max
    }
}
