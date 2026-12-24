// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/macro_studio.rs — the macros in the studio itself.
//!
//! The module holds the part of the macro engine that belongs to the
//! studio: it starts and stops a recording, it fires a macro of the
//! store and it moves the running replay forward.  The state of the
//! macro engine itself lives in `dj/macros.rs`.

use std::path::{Path, PathBuf};

use phairdj_macros::{SampleClock, TransitionMode};

use super::macro_controls::{anchor_deck, apply_event};
use super::macro_transition::{transition_outgoing_deck, ReplayAnchor};
use super::*;

/// The name of the directory the macros live in, inside the data area of
/// the user.
pub const MACRO_DIRECTORY: &str = "macros";

/// The message that tells the studio that a macro is already replaying.
const MACRO_ALREADY_REPLAYING: &str = "A macro is already replaying.";

/// The message that tells the studio that the tempo of the deck is not
/// known, so that a macro cannot be replayed.
const MACRO_TEMPO_UNKNOWN: &str =
    "The tempo of the deck is not known; the macro cannot be replayed.";

/// The directory the macros live in, inside the data area of the user.
///
/// The application names the directory of the studio and the agent bridge
/// names it as well: one place, so that both write into the same store.
pub fn macro_root_in(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(MACRO_DIRECTORY)
}

/// The studio and the macro engine.
///
impl DjState {
    /// The macro state of the studio.
    pub fn macros(&self) -> &MacroState {
        &self.macros
    }

    /// Tell the macro engine about a change of a control.
    ///
    /// The change of the user is written into the running recording and
    /// takes the channel away from a running macro, so that the user
    /// has the control of it (MACRO-007).
    pub(super) fn note_macro_control(&mut self, channel: &str, value: f32) {
        if let Some(error) = self.macros.note_control(channel, value) {
            self.errors.push(error);
        }
    }

    /// Name the directory the macros live in.
    pub fn set_macro_root(&mut self, root: PathBuf) {
        self.macros.set_root(root);
    }

    /// Read the list of the macros of the store.
    pub fn refresh_macro_list(&mut self) {
        if let Err(error) = self.macros.refresh_saved() {
            self.errors.push(error);
        }
    }

    /// Start a recording of the control changes of the user.
    pub(super) fn start_macro_record(&mut self) {
        if self.macros.is_recording() {
            self.notice = Some("A recording is already running.".to_string());
            return;
        }

        if self.macros.is_replaying() {
            self.notice = Some("A macro is replaying; stop it before recording.".to_string());
            return;
        }

        let anchor = anchor_deck(self);
        let tracks = [self.deck(DECK_A).track_id, self.deck(DECK_B).track_id];

        match self.macros.begin_recording(anchor, tracks) {
            Ok(()) => {
                self.notice = Some(
                    "The macro recorder is running: move a fader, the crossfader, \
                     an equaliser band or a filter."
                        .to_string(),
                )
            }
            Err(error) => self.errors.push(error),
        }
    }

    /// Stop the recording and save the macro in the store.
    pub(super) fn stop_macro_record(&mut self) {
        if !self.macros.is_recording() {
            self.notice = Some("No recording is running.".to_string());
            return;
        }

        // The name the user typed is the name of the macro; without a
        // name the studio names the macro itself.
        let name = self.macros.recording_name();
        match self.macros.end_recording(&name) {
            Ok(summary) => {
                // The name belongs to the macro that was saved; the next
                // recording starts with an empty name again.
                self.macros.clear_macro_name_input();
                self.notice = Some(format!(
                    "The macro '{}' was saved ({} event(s)).",
                    summary.name, summary.event_count
                ))
            }
            Err(error) => self.errors.push(error),
        }
    }

    /// Write the name the user gave to the macro that is recorded.
    pub(super) fn set_macro_name(&mut self, name: String) {
        self.macros.set_macro_name_input(name);
    }

    /// Start the replay of a macro of the store.
    pub(super) fn start_macro_replay(&mut self, id: &str) {
        match self.start_macro_replay_for_agent(id, None) {
            Ok(()) => {}
            Err(error) => {
                if error == MACRO_ALREADY_REPLAYING {
                    self.notice = Some(error);
                } else {
                    self.errors.push(error);
                }
            }
        }
    }

    /// Start the replay of a macro on behalf of an external agent.
    ///
    /// The function reports the outcome, so that the agent learns whether
    /// the replay really began.  The deck names the deck the replay is
    /// anchored to; without a deck the studio takes the deck that plays.
    pub(super) fn start_macro_replay_for_agent(
        &mut self,
        id: &str,
        deck: Option<u32>,
    ) -> Result<(), String> {
        if self.macros.is_replaying() {
            return Err(MACRO_ALREADY_REPLAYING.to_string());
        }

        let tempo = match deck {
            Some(index) => {
                let state = self.deck(index);
                if state.bpm <= 0.0 {
                    return Err(MACRO_TEMPO_UNKNOWN.to_string());
                }
                state.bpm * state.tempo_ratio
            }
            None => match anchor_deck(self) {
                Some((_, bpm)) => bpm,
                None => return Err(MACRO_TEMPO_UNKNOWN.to_string()),
            },
        };

        // The replay is anchored to the deck it starts on, when that
        // deck plays: the frames of the playhead carry the macro from
        // then on (MACRO-004).
        let anchor = self.replay_anchor_for(deck);

        self.macros.begin_replay_anchored(id, tempo, anchor)?;
        self.notice = Some(format!(
            "The macro '{}' is replaying.",
            self.macros.replay_name().unwrap_or_default()
        ));
        Ok(())
    }

    /// Start a built-in transition of the studio (MACRO-005).
    ///
    /// The transition is built by the macro crate, anchored to the deck
    /// that plays and replayed at once: one click, one transition.
    pub(super) fn start_transition_macro(&mut self, mode: TransitionMode, target_deck: u32) {
        if self.macros.is_replaying() {
            self.notice = Some(MACRO_ALREADY_REPLAYING.to_string());
            return;
        }

        let target = if target_deck == DECK_B {
            DECK_B
        } else {
            DECK_A
        };
        let outgoing = transition_outgoing_deck(target);

        // The transition follows the deck that plays: the bass that is
        // taken away and the echo that opens belong to that deck.
        let anchor_deck = if self.deck(outgoing).playing {
            Some(outgoing)
        } else if self.deck(target).playing {
            Some(target)
        } else {
            None
        };

        let Some(tempo) = anchor_deck
            .and_then(|deck| self.effective_bpm(deck))
            .or_else(|| self.known_bpm())
        else {
            self.errors.push(MACRO_TEMPO_UNKNOWN.to_string());
            return;
        };

        let anchor =
            anchor_deck.map(|deck| ReplayAnchor::new(deck, self.deck(deck).position_frames));

        match self
            .macros
            .begin_transition(mode, target as u8, tempo, anchor)
        {
            Ok(()) => {
                self.notice = Some(format!(
                    "The transition '{}' runs on deck {}.",
                    self.macros.replay_name().unwrap_or_default(),
                    if target == DECK_B { "B" } else { "A" }
                ));
            }
            Err(error) => self.errors.push(error),
        }
    }

    /// The anchor of a replay that starts now.
    ///
    /// The replay follows the deck it is started on, when that deck
    /// plays.  A deck that does not play has no playhead to follow,
    /// and the replay falls back to the clock of the machine.
    fn replay_anchor_for(&self, deck: Option<u32>) -> Option<ReplayAnchor> {
        let index = match deck {
            Some(index) => index,
            None => anchor_deck(self).map(|(deck, _tempo)| deck)?,
        };

        let slot = self.deck_at(index as usize)?;
        if !slot.playing {
            return None;
        }

        Some(ReplayAnchor::new(index, slot.position_frames))
    }

    /// The tempo of a deck, as it sounds: the tempo of the track
    /// multiplied by the speed it is played at.
    fn effective_bpm(&self, deck: u32) -> Option<f32> {
        let slot = self.deck_at(deck as usize)?;
        if slot.bpm <= 0.0 {
            return None;
        }
        Some(slot.bpm * slot.tempo_ratio)
    }

    /// The tempo of the first deck that knows one.
    fn known_bpm(&self) -> Option<f32> {
        for index in [DECK_A, DECK_B] {
            if let Some(bpm) = self.effective_bpm(index) {
                return Some(bpm);
            }
        }
        None
    }

    /// The clock of the deck the running replay is anchored to.
    ///
    /// The clock is the answer of the engine: the position of the
    /// playhead, the sample rate of the engine and the tempo the deck
    /// sounds at.  A deck that does not play has no clock, and the
    /// replay follows the wall clock of the machine instead.
    fn replay_clock(&self) -> Option<SampleClock> {
        let anchor = self.macros.replay_anchor()?;
        let slot = self.deck_at(anchor.deck as usize)?;

        if !slot.playing || slot.bpm <= 0.0 {
            return None;
        }

        Some(SampleClock {
            frames: slot.position_frames,
            sample_rate: self.sample_rate(),
            bpm: slot.bpm * slot.tempo_ratio,
        })
    }

    /// Stop the running replay.
    pub(super) fn stop_macro_replay(&mut self) {
        if !self.macros.is_replaying() {
            self.notice = Some("No macro is replaying.".to_string());
            return;
        }

        self.macros.end_replay();
        self.notice = Some("The macro replay was stopped.".to_string());
    }

    /// Remove a macro from the store.
    pub(super) fn delete_macro(&mut self, id: &str) {
        match self.macros.remove(id) {
            Ok(()) => self.notice = Some("The macro was deleted.".to_string()),
            Err(error) => self.errors.push(error),
        }
    }

    /// Move the replay of the macro forward and apply the due events.
    ///
    /// The call is the tick of the studio: every 33 ms the replay is
    /// asked which events are due, and the events are handed to the
    /// very handlers the messages of the interface use.
    pub(super) fn tick_macros(&mut self, delta: f32) {
        let clock = self.replay_clock();
        let due = self.macros.poll_due(delta, clock);
        if due.is_empty() {
            return;
        }

        self.macros.begin_applying();
        for event in due {
            apply_event(self, &event.channel, event.value);
        }
        self.macros.end_applying();
    }

    /// The tick of the studio.
    ///
    /// The tick reads the engine and moves the running macro forward.
    pub(super) fn tick(&mut self) {
        self.refresh();
        // A macro that waits for a phrase of a deck fires as soon as the
        // playhead of that deck has reached the boundary (MACRO-003).
        self.tick_armed_macro();
        let delta = self.macros.tick_delta();
        self.tick_macros(delta);
    }
}
