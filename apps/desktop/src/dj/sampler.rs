// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! dj/sampler.rs — the performance sampler of the studio (SAMPLER-001).
//!
//! The sampler holds four pads.  A pad plays a short audio file — a
//! sound effect, a loop of a phrase, a vocal chop — that the user
//! triggers with the hand or with a pad of the controller.
//!
//! Three rules hold throughout:
//!
//!   * loading a sample decodes the file, so the load runs on a worker
//!     thread and never on the thread that draws the window;
//!   * the choke group belongs to the studio, not to the engine: a pad
//!     that chokes takes the sample away from the other pads that choke
//!     as well, by stopping them before it is triggered;
//!   * a pad that holds no file makes no sound: the studio says so
//!     instead of pretending that a pad was played.
//!
//! The pads are mixed into the master bus of the engine before its peak
//! limiter, so a sampler hit never clips the output.
//!
//! The pads of the user survive a restart: the kit of the sampler is
//! written into the configuration directory of the platform every time a
//! pad changes, and it is read again when the application starts (see
//! [`sampler_kit`](super::sampler_kit)).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use phairdj_audio::Engine;

use super::{DjMessage, DjState, EngineCommand};

/// The number of pads of the performance sampler.
pub const SAMPLER_SLOT_COUNT: usize = phairdj_audio::SAMPLER_SLOT_COUNT as usize;

/// The gain of a pad that was never touched: unity.
pub const DEFAULT_SAMPLE_GAIN: f32 = 1.0;

/// The smallest gain a pad can have.
pub const MIN_SAMPLE_GAIN: f32 = 0.0;

/// The greatest gain a pad can have.
pub const MAX_SAMPLE_GAIN: f32 = 2.0;

/// One pad of the performance sampler.
#[derive(Debug, Clone, PartialEq)]
pub struct SamplerPadState {
    /// The name of the sample, when the pad holds one.
    pub name: Option<String>,
    /// The file of the sample, when the pad holds one.
    pub path: Option<PathBuf>,
    /// The linear gain of the pad: 1.0 = unity.
    pub gain: f32,
    /// True when the sample repeats.
    pub loop_enabled: bool,
    /// True while the sample of the pad sounds.
    pub playing: bool,
    /// True when the pad takes the sample away from the other pads of
    /// the choke group.
    pub choke_enabled: bool,
}

impl Default for SamplerPadState {
    fn default() -> Self {
        Self {
            name: None,
            path: None,
            gain: DEFAULT_SAMPLE_GAIN,
            loop_enabled: false,
            playing: false,
            choke_enabled: false,
        }
    }
}

/// The state of the performance sampler.
#[derive(Debug, Clone)]
pub struct SamplerState {
    /// The pads of the sampler.
    pub pads: [SamplerPadState; SAMPLER_SLOT_COUNT],
}

impl Default for SamplerState {
    fn default() -> Self {
        Self {
            pads: std::array::from_fn(|_| SamplerPadState::default()),
        }
    }
}

/// The load of a sample that a worker thread carries out.
///
/// The request names the pad and the file, so that the result of the
/// load can be matched with the pad it belongs to.
#[derive(Debug, Clone)]
pub struct SampleRequest {
    /// The pad the sample is loaded into: 0 = pad 1 … 3 = pad 4.
    pub slot: u8,
    /// The file of the sample.
    pub path: PathBuf,
    /// True when the load restores the kit of the user at the start of
    /// the application.
    ///
    /// A restored sample that cannot be decoded keeps its place in the
    /// kit: the file of the user may come back, and the kit is not
    /// rewritten behind his back.
    pub restored: bool,
}

impl DjState {
    /// The state of the performance sampler.
    pub fn sampler(&self) -> &SamplerState {
        &self.sampler
    }

    /// Load a sample into a pad of the performance sampler.
    ///
    /// The file is decoded on a worker thread, so the window keeps
    /// drawing while the sample is loaded.
    pub(super) fn load_sample(&mut self, slot: u8, path: PathBuf) -> Task<DjMessage> {
        let Some(index) = pad_index(slot) else {
            self.errors
                .push(format!("The sampler has no pad {}.", slot as usize + 1));
            return Task::none();
        };

        // The interface shows the file of the pad right away: the user
        // sees which pad was armed, even when the file cannot be
        // decoded.
        if let Some(pad) = self.sampler.pads.get_mut(index) {
            pad.path = Some(path.clone());
            pad.name = Some(sample_name(&path));
            pad.playing = false;
        }

        // The kit of the user follows the pad: the file the user loaded
        // is written into the kit before the file is decoded.
        self.persist_sampler_kit();

        let Some(engine) = self.engine.clone() else {
            // Without an engine nothing sounds.  The pads are loaded
            // again when the audio streams are opened.
            return Task::none();
        };

        load_task(
            engine,
            SampleRequest {
                slot,
                path,
                restored: false,
            },
        )
    }

    /// Trigger a pad of the performance sampler.
    ///
    /// A pad that chokes takes the sample away from the other pads of
    /// the choke group: they are stopped before the pad is triggered.
    pub(super) fn trigger_sample(&mut self, slot: u8) {
        let Some(index) = pad_index(slot) else {
            self.errors
                .push(format!("The sampler has no pad {}.", slot as usize + 1));
            return;
        };

        if self.sampler.pads[index].path.is_none() {
            self.errors
                .push(format!("Pad {}: no sample is loaded.", index + 1));
            return;
        }

        let Some(engine) = self.engine.clone() else {
            self.errors
                .push("The audio engine is not running; the sampler is silent.".to_string());
            return;
        };

        // The choke group: every pad that chokes as well and still
        // sounds gives way to the pad the user triggered.
        if self.sampler.pads[index].choke_enabled {
            for other in 0..SAMPLER_SLOT_COUNT {
                if other == index {
                    continue;
                }
                if !self.sampler.pads[other].choke_enabled {
                    continue;
                }
                if !self.sampler.pads[other].playing {
                    continue;
                }
                self.stop_pad(other, &engine);
            }
        }

        match engine.trigger_sample(slot as u32) {
            Ok(()) => {
                self.dispatched.push(EngineCommand::TriggerSample { slot });
                if let Some(pad) = self.sampler.pads.get_mut(index) {
                    pad.playing = true;
                }
            }
            Err(error) => self.errors.push(format!(
                "Pad {}: the sample could not be triggered ({error}).",
                index + 1
            )),
        }
    }

    /// Stop a pad of the performance sampler.
    pub(super) fn stop_sample(&mut self, slot: u8) {
        let Some(index) = pad_index(slot) else {
            self.errors
                .push(format!("The sampler has no pad {}.", slot as usize + 1));
            return;
        };

        let Some(engine) = self.engine.clone() else {
            if let Some(pad) = self.sampler.pads.get_mut(index) {
                pad.playing = false;
            }
            return;
        };

        self.stop_pad(index, &engine);
    }

    /// Set the gain of a pad of the performance sampler.
    ///
    /// The gain is a linear gain between zero and two: 1.0 is unity.
    pub(super) fn set_sample_gain(&mut self, slot: u8, gain: f32) {
        let Some(index) = pad_index(slot) else {
            self.errors
                .push(format!("The sampler has no pad {}.", slot as usize + 1));
            return;
        };

        let gain = gain.clamp(MIN_SAMPLE_GAIN, MAX_SAMPLE_GAIN);

        if let Some(pad) = self.sampler.pads.get_mut(index) {
            pad.gain = gain;
        }

        self.send_pad_gain_to_engine(index, gain);
        self.persist_sampler_kit();
    }

    /// Send the gain of a pad to the engine.
    ///
    /// The engine knows the level of every pad; the studio only tells
    /// it.  A studio without an engine keeps the gain for the engine
    /// that is opened later.
    pub(super) fn send_pad_gain_to_engine(&mut self, index: usize, gain: f32) {
        let slot = index as u8;

        let Some(engine) = self.engine.clone() else {
            return;
        };

        match engine.set_sample_gain(slot as u32, gain) {
            Ok(()) => self
                .dispatched
                .push(EngineCommand::SetSampleGain { slot, gain }),
            Err(error) => self.errors.push(format!(
                "Pad {}: the gain could not be changed ({error}).",
                index + 1
            )),
        }
    }

    /// Send the loop of a pad to the engine.
    ///
    /// A studio without an engine keeps the loop for the engine that is
    /// opened later.
    pub(super) fn send_pad_loop_to_engine(&mut self, index: usize, enabled: bool) {
        let slot = index as u8;

        let Some(engine) = self.engine.clone() else {
            return;
        };

        match engine.set_sample_loop(slot as u32, enabled) {
            Ok(()) => self
                .dispatched
                .push(EngineCommand::SetSampleLoop { slot, enabled }),
            Err(error) => self.errors.push(format!(
                "Pad {}: the loop could not be changed ({error}).",
                index + 1
            )),
        }
    }

    /// Switch the loop of a pad of the performance sampler on or off.
    pub(super) fn toggle_sample_loop(&mut self, slot: u8) {
        let Some(index) = pad_index(slot) else {
            self.errors
                .push(format!("The sampler has no pad {}.", slot as usize + 1));
            return;
        };

        let enabled = !self.sampler.pads[index].loop_enabled;

        if let Some(pad) = self.sampler.pads.get_mut(index) {
            pad.loop_enabled = enabled;
        }

        self.send_pad_loop_to_engine(index, enabled);
        self.persist_sampler_kit();
    }

    /// Switch the choke of a pad of the performance sampler on or off.
    ///
    /// The choke lives in the studio: the engine knows no groups.
    pub(super) fn toggle_sample_choke(&mut self, slot: u8) {
        let Some(index) = pad_index(slot) else {
            self.errors
                .push(format!("The sampler has no pad {}.", slot as usize + 1));
            return;
        };

        if let Some(pad) = self.sampler.pads.get_mut(index) {
            pad.choke_enabled = !pad.choke_enabled;
        }

        self.persist_sampler_kit();
    }

    /// Load the samples of the pads that were restored at the start.
    ///
    /// The decoding of a file is the slow part of a load, so it runs on
    /// its own thread and not on the thread that draws the window.  A
    /// studio without an engine loads nothing: the pads are loaded
    /// again when the audio streams are opened.
    pub(super) fn sampler_restore_task(&mut self) -> Task<DjMessage> {
        let pending = self.take_sampler_restore();

        if pending.is_empty() {
            return Task::none();
        }

        let Some(engine) = self.engine.clone() else {
            return Task::none();
        };

        let tasks = pending.into_iter().map(|(slot, path)| {
            load_task(
                engine.clone(),
                SampleRequest {
                    slot,
                    path,
                    restored: true,
                },
            )
        });

        Task::batch(tasks)
    }

    /// Read the state of the pads from the engine.
    ///
    /// The tick of the interface calls it: the engine knows whether a
    /// sample still sounds, the studio only asks.
    pub(super) fn refresh_sampler(&mut self) {
        let Some(engine) = self.engine.clone() else {
            for pad in self.sampler.pads.iter_mut() {
                pad.playing = false;
            }
            return;
        };

        for (index, pad) in self.sampler.pads.iter_mut().enumerate() {
            pad.playing = engine.is_sample_playing(index as u32);
        }
    }

    /// Stop a pad and tell the engine about it.
    fn stop_pad(&mut self, index: usize, engine: &Engine) {
        let slot = index as u8;

        match engine.stop_sample(slot as u32) {
            Ok(()) => {
                self.dispatched.push(EngineCommand::StopSample { slot });
                if let Some(pad) = self.sampler.pads.get_mut(index) {
                    pad.playing = false;
                }
            }
            Err(error) => self.errors.push(format!(
                "Pad {}: the sample could not be stopped ({error}).",
                index + 1
            )),
        }
    }
}

/// Answer the result of a load that a worker thread carried out.
///
/// A load that failed leaves the pad empty: the pad shows the file it
/// really holds and the error says why the file was refused.
///
/// A load that restores the kit of the user is different: the pad keeps
/// its file, because the file of the user may come back and the kit is
/// not rewritten behind his back.
pub(super) fn apply_sample_loaded(
    state: &mut DjState,
    request: SampleRequest,
    result: Result<(), String>,
) {
    match result {
        Ok(()) => {
            state.dispatched.push(EngineCommand::LoadSample {
                slot: request.slot,
                path: request.path,
            });
        }
        Err(error) => {
            if !request.restored {
                if let Some(index) = pad_index(request.slot) {
                    if let Some(pad) = state.sampler.pads.get_mut(index) {
                        pad.path = None;
                        pad.name = None;
                        pad.playing = false;
                    }
                }

                // The kit of the user follows the pad: the file that
                // could not be decoded is not in the kit any more.
                state.persist_sampler_kit();
            }

            state.errors.push(format!(
                "Pad {}: the sample could not be loaded ({error}).",
                request.slot as usize + 1
            ));
        }
    }
}

/// Load a sample into the engine.
///
/// The decoding of the file is the slow part of the load, so it runs on
/// its own thread and not on the thread that draws the window.
pub(super) fn load_into_engine(engine: &Engine, request: &SampleRequest) -> Result<(), String> {
    engine
        .load_sample(request.slot as u32, &request.path)
        .map_err(|error| error.to_string())
}

/// Load a sample on a worker thread.
///
/// The decoding of the file is the slow part of the load, so it runs on
/// its own thread and not on the thread that draws the window.
fn load_task(engine: Arc<Engine>, request: SampleRequest) -> Task<DjMessage> {
    let answered = request.clone();

    Task::perform(
        async move {
            let (sender, receiver) = iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let result = load_into_engine(&engine, &request);
                let _ = sender.send(result);
            });
            receiver.await.ok()
        },
        move |result| DjMessage::SampleLoaded {
            request: answered.clone(),
            result: result.unwrap_or_else(|| Err("The worker thread did not answer.".to_string())),
        },
    )
}

/// The place of a pad in the state of the sampler.
///
/// The answer is `None` when the pad does not exist.
fn pad_index(slot: u8) -> Option<usize> {
    let index = slot as usize;
    if index < SAMPLER_SLOT_COUNT {
        Some(index)
    } else {
        None
    }
}

/// The name a pad shows for a file.
///
/// The name is the name of the file without its folder and without its
/// extension: it is short enough for the pad and long enough to tell
/// two samples of the same folder apart.
pub(super) fn sample_name(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}
