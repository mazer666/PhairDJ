// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/readback.rs — the one pass that reads the engine.
//!
//! The engine owns a part of the truth of the studio: the playhead of the
//! decks, the state of their transport, the loop that runs on them, the
//! hidden playhead of the slip mode, the mixer strip of the decks, the
//! position of the crossfader, the level meters, the pads of the
//! performance sampler and the timer of the master mix recorder.
//!
//! The tick of the studio reads all of it in one pass and applies it in
//! one place:
//!
//!   * [`EngineSnapshot`] is the whole truth of the engine at one moment;
//!   * [`EngineTelemetrySource`] is the narrow door the studio reads
//!     through, so that a test can hand over a snapshot that was written
//!     by hand — without an audio device and without a second copy of the
//!     logic;
//!   * [`DjState::sync_from_engine_snapshot`] applies the snapshot to the
//!     state of the studio, and it is the only place that does.
//!
//! Every value the engine owns is applied at once: the studio never shows
//! a playhead of one moment next to a level of another moment.
//!
//! A studio without an engine is not a studio with a silent engine: there
//! is nothing to read back, so the state the interface holds stays as it
//! is, the master falls back to silence and the pads of the sampler are
//! quiet.

use phairdj_audio::{CrossfaderCurve, DeckMixerState, Engine, StereoLevels};

use super::sampler::SAMPLER_SLOT_COUNT;
use super::{DeckState, DjState, DECK_A, DECK_B, DECK_COUNT};

/// What the engine says about one deck.
///
/// The values are the truth of the engine and nothing else: the studio
/// keeps the rest of the deck — the track, the tempo and the position of
/// the hot cue points — in its own state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckTelemetry {
    /// The playhead of the deck, in frames.
    pub position_frames: u64,
    /// True while the deck plays.
    pub playing: bool,
    /// The peak levels of the deck, behind its own mixer strip.
    pub levels: StereoLevels,
    /// The region of the loop that runs on the deck.
    ///
    /// `None` means that the deck holds no loop: the end of a
    /// beat-roll and the release of the slip mode clear the loop in the
    /// engine, and the interface has to follow it (DECK-001).
    pub loop_region: Option<(u64, u64)>,
    /// True while the slip mode of the deck is engaged.
    pub slip_enabled: bool,
    /// The hidden playhead of the slip mode, in frames.
    pub slip_frame: u64,
    /// The mixer strip of the deck, as the engine holds it.
    ///
    /// The strip is the truth of the engine: the equaliser, the trim,
    /// the fader, the filter and the effects of the deck are the values
    /// the engine really plays with.
    ///
    /// `None` means that the engine could not report the strip: the
    /// studio keeps the values it holds.
    pub mixer: Option<DeckMixerState>,
    /// The jog bend of the deck, 1.0 = the normal speed.
    ///
    /// The engine owns the bend of the platter: it says how fast the
    /// deck really plays while the platter is turned.
    pub jog_bend: f32,
    /// True while the vinyl brake of the deck runs.
    ///
    /// The engine owns the brake: it says whether the ramp still runs.
    pub vinyl_braking: bool,
}

impl DeckTelemetry {
    /// The truth of a deck that stands still and says nothing.
    pub const SILENT: DeckTelemetry = DeckTelemetry {
        position_frames: 0,
        playing: false,
        levels: StereoLevels::SILENT,
        loop_region: None,
        slip_enabled: false,
        slip_frame: 0,
        mixer: None,
        jog_bend: 1.0,
        vinyl_braking: false,
    };
}

/// The whole truth of the engine at one moment.
///
/// The snapshot is read in one pass and applied in one place, so that the
/// interface never mixes two moments of the engine.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineSnapshot {
    /// True when an engine is there to be asked.
    ///
    /// A studio without an engine has nothing to read back: the state it
    /// holds stays as it is.
    pub engine_present: bool,
    /// True while the engine runs.
    ///
    /// An engine that is there but does not run answers every question
    /// with silence: the decks stand still and the meters are quiet.
    pub engine_running: bool,
    /// The truth of every deck of the studio.
    pub decks: [DeckTelemetry; DECK_COUNT],
    /// The peak levels of the master output.
    pub master_levels: StereoLevels,
    /// The number of underruns the engine counted.
    pub underruns: u64,
    /// True while the sample of the pad still sounds.
    pub sample_playing: [bool; SAMPLER_SLOT_COUNT],
    /// True while the engine records the master mix.
    pub recording_active: bool,
    /// The frames the recorder of the engine captured.
    pub recorded_frames: u64,
    /// The sample rate the engine runs at.
    pub sample_rate: u32,
    /// The position of the crossfader, 0.0 = deck A, 1.0 = deck B.
    ///
    /// `None` means that the engine could not report the position: the
    /// studio keeps the value it holds.
    pub crossfader: Option<f32>,
    /// The curve the crossfader follows (MIXER-003).
    ///
    /// The curve belongs to the mixer of the engine: the studio shows
    /// the curve that shapes the blend the engine really plays with.
    ///
    /// `None` means that the engine could not report the curve: the
    /// studio keeps the curve it holds.
    pub crossfader_curve: Option<CrossfaderCurve>,
    /// True while the engine previews a track on the cue bus.
    ///
    /// The engine owns the preview: it says whether one runs, so that
    /// the studio clears its own state when the preview ends by itself.
    pub previewing: bool,
    /// True while the cue bus of the engine is split.
    ///
    /// The engine owns the split: it says whether the left channel of
    /// the headphones carries the cue bus and the right channel carries
    /// the master bus.
    ///
    /// `None` means that the engine could not report the switch: the
    /// studio keeps the value it holds.
    pub cue_split_enabled: Option<bool>,
}

impl EngineSnapshot {
    /// The truth of a studio without an engine.
    ///
    /// The snapshot holds no truth at all: there is nothing to read back
    /// from an engine that is not there.
    pub fn absent() -> Self {
        Self {
            engine_present: false,
            engine_running: false,
            decks: [DeckTelemetry::SILENT; DECK_COUNT],
            master_levels: StereoLevels::SILENT,
            underruns: 0,
            sample_playing: [false; SAMPLER_SLOT_COUNT],
            recording_active: false,
            recorded_frames: 0,
            sample_rate: 0,
            crossfader: None,
            crossfader_curve: None,
            previewing: false,
            cue_split_enabled: None,
        }
    }
}

/// The door the studio reads the engine through.
///
/// The trait keeps the read of the engine in one place: the studio asks
/// for the whole truth at once and never for a single value in the
/// middle of a tick.  A test can implement the trait and hand over a
/// snapshot that was written by hand, so that the behaviour of the
/// studio can be checked without an audio device.
pub trait EngineTelemetrySource {
    /// Read the whole truth of the engine in one pass.
    fn snapshot(&self) -> EngineSnapshot;
}

impl EngineTelemetrySource for Engine {
    fn snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            engine_present: true,
            engine_running: self.is_running(),
            decks: [deck_telemetry(self, DECK_A), deck_telemetry(self, DECK_B)],
            master_levels: self.master_levels().unwrap_or(StereoLevels::SILENT),
            underruns: self.underrun_count(),
            sample_playing: std::array::from_fn(|slot| self.is_sample_playing(slot as u32)),
            recording_active: self.is_recording(),
            recorded_frames: self.recorded_frames(),
            sample_rate: self.sample_rate(),
            crossfader: self.crossfader().ok(),
            crossfader_curve: Some(self.crossfader_curve()),
            previewing: self.is_previewing(),
            cue_split_enabled: Some(self.is_cue_split()),
        }
    }
}

/// The truth of one deck, read in one pass.
fn deck_telemetry(engine: &Engine, deck: u32) -> DeckTelemetry {
    DeckTelemetry {
        position_frames: engine.position(deck),
        playing: engine.is_playing(deck),
        levels: engine.deck_levels(deck).unwrap_or(StereoLevels::SILENT),
        loop_region: engine.loop_region(deck),
        slip_enabled: engine.slip_enabled(deck),
        slip_frame: engine.slip_frame(deck),
        mixer: engine.deck_mixer_state(deck).ok(),
        jog_bend: engine.jog_bend(deck),
        vinyl_braking: engine.is_vinyl_braking(deck),
    }
}
impl DjState {
    /// The truth of the engine as the tick of the studio read it last.
    ///
    /// A studio that has not read the engine yet holds the truth of a
    /// studio without an engine: there is nothing to show, and the
    /// diagnostics say so instead of inventing a state.
    pub fn latest_snapshot(&self) -> &EngineSnapshot {
        &self.latest_snapshot
    }

    /// Read the engine and apply its truth to the studio.
    ///
    /// The tick of the studio calls this every 33 ms.  The engine is
    /// asked once, and the answer is applied in one place.
    pub(super) fn sync_from_engine(&mut self) {
        let snapshot = match self.engine.as_ref() {
            Some(engine) => engine.snapshot(),
            None => EngineSnapshot::absent(),
        };

        self.sync_from_engine_snapshot(&snapshot);
    }

    /// Apply the truth of the engine to the state of the studio.
    ///
    /// Every value the engine owns is applied at once: the playhead and
    /// the transport of a deck, the loop that runs on it, the hidden
    /// playhead of the slip mode, the mixer strip of the deck, the
    /// position of the crossfader, the level meters and their latches,
    /// the pads of the performance sampler, the underruns and the timer
    /// of the master mix recorder.
    ///
    /// A studio without an engine keeps the state it holds: there is
    /// nothing to read back, so nothing is invented.  The master falls
    /// back to silence and the pads of the sampler are quiet.
    ///
    /// The method is public so that a test can hand over a truth that was
    /// written by hand: the studio can be checked without an audio
    /// device.
    pub fn sync_from_engine_snapshot(&mut self, snapshot: &EngineSnapshot) {
        // The snapshot is kept as it was read: the diagnostics panel and
        // the exported report show the truth of the engine, not the truth
        // of the interface about the engine.
        self.latest_snapshot = snapshot.clone();

        // A preview that ended by itself leaves no accent behind: the
        // engine is the truth about the preview (LIB-010).
        if !snapshot.previewing {
            self.previewing_track = None;
        }

        if !snapshot.engine_present {
            self.apply_silence_without_engine(snapshot);
            return;
        }

        self.apply_deck_telemetry(snapshot);
        self.apply_mixer_telemetry(snapshot);
        self.apply_sampler_telemetry(snapshot);
        self.apply_recorder_telemetry(snapshot);

        // The underruns are a counter of the engine: the studio shows
        // the number the engine counted.
        self.underruns = snapshot.underruns;
    }

    /// The truth of every deck, applied to the decks.
    ///
    /// The decks keep their own truth apart: the playhead of deck A
    /// never moves the playhead of deck B, and the loop of one deck never
    /// runs on the other.
    fn apply_deck_telemetry(&mut self, snapshot: &EngineSnapshot) {
        for (index, telemetry) in snapshot.decks.iter().enumerate() {
            let deck = index as u32;

            let Some(slot) = self.deck_mut(deck) else {
                continue;
            };

            slot.position_frames = telemetry.position_frames;
            slot.playing = telemetry.playing;
            slot.levels = telemetry.levels;
            slot.slip_enabled = telemetry.slip_enabled;

            // The bend of the platter and the vinyl brake belong to the
            // engine: it says how fast the deck really plays and
            // whether the ramp still runs.
            slot.jog_bend = telemetry.jog_bend;
            slot.vinyl_braking = telemetry.vinyl_braking;

            // The hidden playhead belongs to the slip mode: it is only
            // read while the mode is engaged.  A deck that does not run
            // in the slip mode keeps the playhead of its last roll, so
            // that the end of the roll can snap the deck back to it.
            if telemetry.slip_enabled {
                slot.slip_frame = telemetry.slip_frame;
            }

            match telemetry.loop_region {
                Some(region) => {
                    slot.loop_enabled = true;
                    slot.loop_region = Some(region);
                }
                None => {
                    slot.loop_enabled = false;
                    slot.loop_region = None;
                    // A beat-roll runs on a loop of the engine: an
                    // engine that holds no loop has no beat-roll.
                    slot.beat_roll_beats = None;
                }
            }

            // The mixer strip of the deck is the truth of the engine:
            // the interface shows the values the engine plays with.
            if let Some(mixer) = telemetry.mixer {
                apply_mixer_state(slot, &mixer);
            }
        }

        // A deck that plays remembers its track: the library marks the
        // tracks that played in this session.
        for index in 0..self.decks.len() {
            self.note_played(index as u32);
        }
    }

    /// The levels of the master and of the decks, applied to the meter.
    ///
    /// The held peak follows the level and the clip latch counts the
    /// peaks that reached the full scale: both work with the helpers of
    /// the meter, so the meter of a channel and the meter of the master
    /// can never disagree about what a clip is.
    fn apply_mixer_telemetry(&mut self, snapshot: &EngineSnapshot) {
        // The crossfader belongs to the engine: the studio shows the
        // position the mixer really uses.
        if let Some(position) = snapshot.crossfader {
            self.mixer.crossfader = position;
        }

        // The curve of the crossfader belongs to the engine as well:
        // the studio shows the curve that shapes the blend the engine
        // really plays with (MIXER-003).
        if let Some(curve) = snapshot.crossfader_curve {
            self.mixer.crossfader_curve = curve;
        }

        // The split of the cue bus belongs to the engine as well: the
        // studio shows the switch the mixer really uses.
        if let Some(enabled) = snapshot.cue_split_enabled {
            self.mixer.cue_split_enabled = enabled;
        }

        self.mixer.master_levels = snapshot.master_levels;

        self.refresh_master_peak_hold();
        self.refresh_clip_latch();
        self.refresh_channel_peak_hold();
        self.refresh_channel_clip_latch();
    }

    /// The pads of the performance sampler, applied to the pads.
    ///
    /// A pad that still sounds is shown as long as the engine knows it.
    fn apply_sampler_telemetry(&mut self, snapshot: &EngineSnapshot) {
        for (index, pad) in self.sampler.pads.iter_mut().enumerate() {
            pad.playing = snapshot.sample_playing.get(index).copied().unwrap_or(false);
        }
    }

    /// The recorder of the master mix, applied to the studio.
    ///
    /// The engine owns the recorder: it says whether it records and how
    /// many frames it captured.  The timer of the button is that number
    /// of frames divided by the sample rate of the engine (RECORD-001).
    fn apply_recorder_telemetry(&mut self, snapshot: &EngineSnapshot) {
        self.recording.active = snapshot.recording_active;

        if !snapshot.recording_active {
            return;
        }

        if snapshot.sample_rate == 0 {
            return;
        }

        self.recording.elapsed_seconds = snapshot.recorded_frames / u64::from(snapshot.sample_rate);
    }

    /// The state of a studio without an engine.
    ///
    /// There is nothing to read back: the state the interface holds stays
    /// as it is, so that a studio that loses its engine does not lose the
    /// track it shows.  The master falls back to silence and the pads of
    /// the sampler are quiet, because nothing sounds any more.
    fn apply_silence_without_engine(&mut self, snapshot: &EngineSnapshot) {
        self.mixer.master_levels = snapshot.master_levels;

        self.refresh_master_peak_hold();
        self.refresh_clip_latch();
        self.refresh_channel_peak_hold();
        self.refresh_channel_clip_latch();

        self.apply_sampler_telemetry(snapshot);
    }
}

// ---------------------------------------------------------------------------
// The mixer strip of a deck
// ---------------------------------------------------------------------------

/// The mixer strip of the engine, applied to a deck.
///
/// The engine owns the truth of the strip: the equaliser, the trim, the
/// fader, the filter and the effects of the deck are the values the
/// engine really plays with.  The studio follows them, so that the
/// interface cannot show a value that the engine does not use.
fn apply_mixer_state(slot: &mut DeckState, mixer: &DeckMixerState) {
    apply_eq_gain(slot, 0, mixer.eq_low);
    apply_eq_gain(slot, 1, mixer.eq_mid);
    apply_eq_gain(slot, 2, mixer.eq_high);

    slot.trim = mixer.trim;
    slot.fader = mixer.fader;

    // The filter of the engine: the sweep, the resonance and the
    // corner frequency that the engine really uses.  The readout of the
    // filter formats that frequency, so the interface holds no second
    // copy of the curve of the filter.
    slot.filter = mixer.filter;
    slot.filter_resonance = mixer.filter_resonance;
    slot.filter_cutoff_hz = Some(mixer.filter_cutoff_hz);

    apply_fx_wet(slot, mixer);
}

/// The gain of a band of the equaliser, as the engine holds it.
///
/// A killed band reports the gain it contributes: zero.  The studio
/// keeps the gain the DJ set, because the engine restores it when the
/// kill is released — the slider of the studio shows the gain, not the
/// kill.
fn apply_eq_gain(slot: &mut DeckState, band: usize, gain: f32) {
    if slot.eq_kill[band] && gain <= 0.0 {
        return;
    }

    match band {
        0 => slot.eq_low = gain,
        1 => slot.eq_mid = gain,
        _ => slot.eq_high = gain,
    }
}

/// The wet share of the effects, as the engine holds it.
///
/// The engine hears the wet share of an effect after the mix of the rack
/// scaled it.  The sliders of the studio keep their meaning, so the
/// value of the engine is divided by the mix of the rack: the slider
/// shows the value that produces the sound of the engine, and the round
/// trip through the engine does not change the sound.
///
/// The mix of the rack itself stays with the studio: the engine knows
/// only the wet share it really plays with, not the scale the studio
/// applies before it sends it.
fn apply_fx_wet(slot: &mut DeckState, mixer: &DeckMixerState) {
    let mix = slot.fx_mix;

    if mix <= 0.0 {
        // The rack is closed: the engine hears nothing, and it cannot
        // tell the studio which wet share the sliders hold.
        return;
    }

    slot.echo_wet = (mixer.fx_echo_wet / mix).clamp(0.0, 1.0);
    slot.reverb_wet = (mixer.fx_reverb_wet / mix).clamp(0.0, 1.0);
    slot.flanger_wet = (mixer.fx_flanger_wet / mix).clamp(0.0, 1.0);
    slot.phaser_wet = (mixer.fx_phaser_wet / mix).clamp(0.0, 1.0);
}
