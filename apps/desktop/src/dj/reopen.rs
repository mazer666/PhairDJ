// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/reopen.rs — the live reopening of the audio streams.
//!
//! Changing the output device, the cue device, the sample rate or the
//! buffer size in the settings has to take effect while PhairDJ runs: a
//! DJ does not restart the application to change the device of the
//! headphones.
//!
//! The engine holds the PortAudio streams, so a new configuration needs
//! a new engine.  The old engine is closed first and the new one is
//! opened afterwards: the streams have to be gone before the same device
//! is opened a second time.
//!
//! The new engine knows nothing about the session, so the state of the
//! mixer and of the decks is sent to it again: the crossfader, the curve
//! of the crossfader, the master gain, the cue bus, the split of the cue
//! bus and the panic mute,
//! and — for every deck —
//! the file, the position, the fader, the equaliser, the filter, the
//! playback speed, the key lock, the effects, the cue points, the loop,
//! the slip mode and the cue source.  A deck that played before plays
//! again afterwards.
//!
//! The pads of the performance sampler are sent to the new engine as
//! well: every pad that holds a file is loaded again, with its gain and
//! with its loop.  A pad that held a sample before holds it afterwards.
//!
//! The state of the interface is not thrown away by the reopening: the
//! session the user sees stays the session the user has.  Only the
//! values that belong to the streams are replaced: the sample rate, the
//! buffer size and the devices.

use std::sync::Arc;

use phairdj_core::config::Settings;

use super::audio_config;
use super::*;

/// The result of a reopening of the audio streams.
#[derive(Debug, Clone, PartialEq)]
pub struct ReopenOutcome {
    /// True when the engine runs after the reopening.
    pub engine_ready: bool,
    /// The reason the engine could not be started.
    ///
    /// `None` when the engine runs.
    pub error: Option<String>,
}

impl DjState {
    /// Reopen the audio streams with the configuration of the settings.
    ///
    /// The function closes the running engine, opens a new one with the
    /// sample rate, the buffer size, the output device and the cue
    /// device of the settings and sends the state of the session to it
    /// again.
    ///
    /// The function never fails: an engine that cannot be opened leaves
    /// the studio without sound and the reason is reported, exactly like
    /// at the start of the application.
    pub fn reopen_audio(&mut self, settings: &Settings) -> ReopenOutcome {
        let configuration = audio_config::audio_configuration(settings);
        let previous_rate = self.sample_rate;
        let next_rate = configuration.engine.sample_rate;
        let next_buffer = configuration.engine.buffer_size;

        // The mixer and the decks are read before the engine is closed:
        // they are the truth about what the new engine has to play.
        let mixer = self.mixer.clone();
        let decks = self.decks.clone();

        // A running recording of the master mix is closed before the
        // streams are opened again: the file of the user is written and
        // the recorder of the new engine starts empty (RECORD-001).
        let recording_notice = self.stop_recording();

        // The old engine is closed before the new one is opened: the
        // streams of PortAudio have to be closed before the same device
        // is opened again.  The waveform worker may still hold a handle
        // of the old engine for a moment; it only reads from it.
        self.engine = None;

        let start = audio_config::start_engine(&configuration);
        let mut warnings = configuration.warnings.clone();
        warnings.extend(start.warnings.iter().cloned());

        self.engine = start.engine.map(Arc::new);
        self.status = match &self.engine {
            Some(_) => EngineStatus::Ready,
            None => EngineStatus::Unavailable(start.error.clone().unwrap_or_else(|| {
                "The audio engine could not be started (no audio device).".to_string()
            })),
        };
        self.sample_rate = next_rate;
        self.buffer_size = next_buffer;
        self.output_device = start.output_device;
        self.cue_device = configuration.cue_device.clone();
        self.active_cue_device = start.cue_device;
        self.has_cue_output = start.has_cue_output;
        self.warnings = warnings;

        // The trace of the session names the reopening, so the tests and
        // the diagnostics see that the streams were opened again.
        self.dispatched.push(EngineCommand::ReopenAudio {
            sample_rate: next_rate,
            buffer_size: next_buffer,
            output_device: configuration.output_device.clone(),
            cue_device: configuration.cue_device.clone(),
        });

        // The range of the tempo fader belongs to the audio settings and
        // is applied to the decks of the session as well.
        let pitch_range = sanitize_pitch_range(settings.audio.pitch_range_pct);
        for deck in self.decks.iter_mut() {
            deck.pitch_range_pct = pitch_range;
        }

        if let Some(engine) = self.engine.clone() {
            self.apply_mixer_state(&engine, &mixer);

            for (index, deck) in decks.iter().enumerate() {
                self.apply_deck_state(&engine, index as u32, deck, previous_rate, next_rate);
            }

            self.apply_sampler_state(&engine);
        }

        let engine_ready = self.engine.is_some();
        let error = match &self.status {
            EngineStatus::Ready => None,
            EngineStatus::Unavailable(reason) => Some(reason.clone()),
        };

        self.notice = Some(match &error {
            Some(reason) => format!("The audio streams could not be reopened: {reason}"),
            None => format!(
                "The audio streams were reopened ({} Hz, {} frames).",
                next_rate, next_buffer
            ),
        });

        // The recording that was closed before the reopening is named
        // in the notice of the session: the file of the user was
        // written, and the user has to know it.
        if let Some(recording) = recording_notice {
            if let Some(notice) = self.notice.as_mut() {
                notice.push(' ');
                notice.push_str(&recording);
            }
        }

        ReopenOutcome {
            engine_ready,
            error,
        }
    }

    /// Send the state of the mixer to the new engine.
    ///
    /// The new engine starts with a neutral mixer, so every value of the
    /// mixer of the session is sent to it again.
    fn apply_mixer_state(&mut self, engine: &Arc<Engine>, mixer: &MixerState) {
        engine.set_crossfader(mixer.crossfader);
        self.dispatched.push(EngineCommand::SetCrossfader {
            value: mixer.crossfader,
        });

        // The new engine starts with the equal-power curve; the curve of
        // the session is sent to it again (MIXER-003).
        let curve = mixer.crossfader_curve;
        match engine.set_crossfader_curve(curve) {
            Ok(()) => self.dispatched.push(EngineCommand::SetCrossfaderCurve {
                curve: curve.code() as u8,
            }),
            Err(error) => self.errors.push(format!(
                "The curve of the crossfader could not be set ({error})."
            )),
        }

        engine.set_master_gain(mixer.master_gain);
        self.dispatched.push(EngineCommand::SetMasterGain {
            value: mixer.master_gain,
        });

        engine.set_cue_mix(mixer.cue_mix);
        self.dispatched.push(EngineCommand::SetCueMix {
            value: mixer.cue_mix,
        });

        engine.set_cue_gain(mixer.cue_gain);
        self.dispatched.push(EngineCommand::SetCueGain {
            value: mixer.cue_gain,
        });

        // The split of the cue bus belongs to the session as well: the
        // new engine starts with the normal blend in both channels.
        engine.set_cue_split(mixer.cue_split_enabled);
        self.dispatched.push(EngineCommand::SetCueSplit {
            enabled: mixer.cue_split_enabled,
        });

        engine.set_panic_mute(mixer.panic_mute);
        self.dispatched.push(EngineCommand::SetPanicMute {
            muted: mixer.panic_mute,
        });
    }

    /// Send the pads of the performance sampler to the new engine.
    ///
    /// The new engine knows nothing about the samples: every pad that
    /// holds a file is loaded again, together with its gain and its
    /// loop.  A pad that holds no file is left alone.
    fn apply_sampler_state(&mut self, engine: &Arc<Engine>) {
        for index in 0..SAMPLER_SLOT_COUNT {
            let slot = index as u8;
            let Some(path) = self.sampler.pads[index].path.clone() else {
                continue;
            };
            let gain = self.sampler.pads[index].gain;
            let loop_enabled = self.sampler.pads[index].loop_enabled;

            match engine.load_sample(slot as u32, &path) {
                Ok(()) => {
                    self.dispatched.push(EngineCommand::LoadSample {
                        slot,
                        path: path.clone(),
                    });

                    match engine.set_sample_gain(slot as u32, gain) {
                        Ok(()) => self
                            .dispatched
                            .push(EngineCommand::SetSampleGain { slot, gain }),
                        Err(error) => self.errors.push(format!(
                            "Pad {}: the gain could not be changed ({error}).",
                            index + 1
                        )),
                    }

                    match engine.set_sample_loop(slot as u32, loop_enabled) {
                        Ok(()) => self.dispatched.push(EngineCommand::SetSampleLoop {
                            slot,
                            enabled: loop_enabled,
                        }),
                        Err(error) => self.errors.push(format!(
                            "Pad {}: the loop could not be changed ({error}).",
                            index + 1
                        )),
                    }
                }
                Err(error) => self.errors.push(format!(
                    "Pad {}: the sample could not be loaded ({error}).",
                    index + 1
                )),
            }
        }
    }

    /// Send the state of a deck to the new engine.
    ///
    /// The deck is named by its number, the frames of the deck are
    /// counted in the sample rate of the engine: a new sample rate means
    /// new frames for the same moment of the track, so the positions are
    /// carried over.
    fn apply_deck_state(
        &mut self,
        engine: &Arc<Engine>,
        deck: u32,
        state: &DeckState,
        previous_rate: u32,
        next_rate: u32,
    ) {
        let mut loaded = false;

        // The file of the deck is loaded again: the new engine knows
        // nothing about it.
        if let Some(path) = state.path.as_ref() {
            match engine.load(deck, path) {
                Ok(()) => {
                    loaded = true;
                    self.dispatched.push(EngineCommand::Load {
                        deck,
                        path: path.clone(),
                    });
                }
                Err(error) => self.errors.push(format!(
                    "Deck {}: The track could not be loaded ({error}).",
                    deck_label(deck)
                )),
            }
        }

        let position = rescale_frames(state.position_frames, previous_rate, next_rate);
        let slip_frame = rescale_frames(state.slip_frame, previous_rate, next_rate);

        if let Some(slot) = self.deck_mut(deck) {
            slot.position_frames = position;
            slot.slip_frame = slip_frame;
        }

        if loaded {
            match engine.seek(deck, position) {
                Ok(()) => self.dispatched.push(EngineCommand::Seek {
                    deck,
                    frame: position,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }

            let total_frames = engine.total_frames(deck);

            if let Some(slot) = self.deck_mut(deck) {
                slot.total_frames = total_frames;
            }
        }

        engine.set_fader(deck, state.fader);
        self.dispatched.push(EngineCommand::SetFader {
            deck,
            value: state.fader,
        });

        // The new engine starts every channel at unity gain; the trim
        // of the user is sent to it again, so the interface and the
        // engine do not disagree about the level of the channel.
        match engine.set_trim(deck, state.trim) {
            Ok(()) => self.dispatched.push(EngineCommand::SetTrim {
                deck,
                value: state.trim,
            }),
            Err(error) => self
                .errors
                .push(format!("Deck {}: {error}", deck_label(deck))),
        }

        let gains = [(0u32, state.eq_low), (1, state.eq_mid), (2, state.eq_high)];

        for (band, gain) in gains {
            let Some(eq_band) = EqBand::from_index(band) else {
                continue;
            };

            match engine.set_eq(deck, eq_band, gain) {
                Ok(()) => self
                    .dispatched
                    .push(EngineCommand::SetEq { deck, band, gain }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        // The new engine kills no band, so only the killed bands are
        // sent to it.
        for band in 0..3u32 {
            if !state.eq_kill[band as usize] {
                continue;
            }

            let Some(eq_band) = EqBand::from_index(band) else {
                continue;
            };

            match engine.set_eq_kill(deck, eq_band, true) {
                Ok(()) => self.dispatched.push(EngineCommand::SetEqKill {
                    deck,
                    band,
                    kill: true,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        match engine.set_filter(deck, state.filter) {
            Ok(()) => self.dispatched.push(EngineCommand::SetFilter {
                deck,
                value: state.filter,
            }),
            Err(error) => self
                .errors
                .push(format!("Deck {}: {error}", deck_label(deck))),
        }

        // The corner frequency of the filter belongs to the engine that
        // plays it: the new engine reports it with the next read-back.
        if let Some(slot) = self.deck_mut(deck) {
            slot.filter_cutoff_hz = None;
        }

        engine.set_tempo_ratio(deck, state.tempo_ratio);
        self.dispatched.push(EngineCommand::SetTempoRatio {
            deck,
            ratio: state.tempo_ratio,
        });

        match engine.set_key_lock(deck, state.key_lock) {
            Ok(()) => self.dispatched.push(EngineCommand::SetKeyLock {
                deck,
                enabled: state.key_lock,
            }),
            Err(error) => self
                .errors
                .push(format!("Deck {}: {error}", deck_label(deck))),
        }

        // The rack scales the wet share of every effect: the engine
        // hears the wet mix of an effect times the mix of the rack.
        let echo_wet = state.fx_wet(state.echo_wet);

        if echo_wet > 0.0 {
            let delay_ms =
                fx::delay_ms_for_division(state.bpm, state.tempo_ratio, state.echo_division);

            match engine.set_fx_echo(deck, echo_wet, state.echo_feedback, delay_ms) {
                Ok(()) => self.dispatched.push(EngineCommand::SetFxEcho {
                    deck,
                    wet: echo_wet,
                    feedback: state.echo_feedback,
                    delay_ms,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        let reverb_wet = state.fx_wet(state.reverb_wet);

        if reverb_wet > 0.0 {
            match engine.set_fx_reverb(deck, reverb_wet, state.reverb_decay) {
                Ok(()) => self.dispatched.push(EngineCommand::SetFxReverb {
                    deck,
                    wet: reverb_wet,
                    decay: state.reverb_decay,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        // The flanger and the phaser are sent again as well: a new
        // engine knows nothing of the effects the deck was playing.
        self.reopen_fx_modulation(deck, engine);

        // The cue point of the transport lives in the state of the
        // deck; a new sample rate means new frames for the same moment
        // of the track, so the frame is carried over.
        let cue_frame = state
            .cue_frame
            .map(|frame| rescale_frames(frame, previous_rate, next_rate));

        // The hot cue pads hold their cue points in the slots of the
        // engine; the frames are carried over as well, so that the
        // pads of the interface and the engine do not disagree.
        let hot_cues: [Option<u64>; HOT_CUE_SLOTS] = std::array::from_fn(|slot| {
            state.hot_cues[slot].map(|frame| rescale_frames(frame, previous_rate, next_rate))
        });

        if let Some(slot) = self.deck_mut(deck) {
            slot.cue_frame = cue_frame;
            slot.hot_cues = hot_cues;
        }

        for (slot, cue) in hot_cues.iter().enumerate() {
            let Some(frame) = *cue else {
                continue;
            };

            match engine.set_cue(deck, slot as u32, frame) {
                Ok(()) => self.dispatched.push(EngineCommand::SetCue {
                    deck,
                    slot: slot as u32,
                    frame,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        // The loop of a running beat-roll comes first: it is shorter
        // than the auto loop, and the deck resumes at the hidden
        // playhead when it ends.  Every other loop is placed at the
        // playhead of the deck again: the region of the old loop is not
        // kept in the interface.
        if let Some(beats) = state.beat_roll_beats {
            let (start, end) = self.beat_roll_region(deck, beats);

            match engine.set_loop(deck, start, end, true) {
                Ok(()) => self.dispatched.push(EngineCommand::SetLoop {
                    deck,
                    start,
                    end,
                    enabled: true,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        } else if state.loop_enabled {
            let (start, end) = self.loop_region(deck);

            match engine.set_loop(deck, start, end, true) {
                Ok(()) => self.dispatched.push(EngineCommand::SetLoop {
                    deck,
                    start,
                    end,
                    enabled: true,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        // The slip mode of the deck is engaged again: the hidden
        // playhead belongs to the session of the user and must not be
        // lost when the streams are opened.
        if state.slip_enabled {
            match engine.set_slip(deck, true) {
                Ok(()) => self.dispatched.push(EngineCommand::SetSlip {
                    deck,
                    enabled: true,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        if state.cue_enabled {
            match engine.set_deck_cue(deck, true) {
                Ok(()) => self.dispatched.push(EngineCommand::SetDeckCue {
                    deck,
                    enabled: true,
                }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }

        // A deck that played before plays again: the session of the user
        // does not stop while the streams are opened.
        if state.playing {
            match engine.play(deck) {
                Ok(()) => self.dispatched.push(EngineCommand::Play { deck }),
                Err(error) => self
                    .errors
                    .push(format!("Deck {}: {error}", deck_label(deck))),
            }
        }
    }
}

/// Carry a position over into another sample rate.
///
/// The frames of the engine count in the sample rate of the engine.  A
/// new sample rate means new frames for the same moment of the track, so
/// a position is carried over instead of being used unchanged.
fn rescale_frames(frame: u64, from_rate: u32, to_rate: u32) -> u64 {
    if from_rate == 0 || to_rate == 0 || from_rate == to_rate {
        return frame;
    }

    let scaled = (frame as f64) * (to_rate as f64) / (from_rate as f64);

    if scaled <= 0.0 {
        return 0;
    }

    scaled.round() as u64
}
