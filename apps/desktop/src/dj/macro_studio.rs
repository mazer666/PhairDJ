// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/macro_studio.rs — the macros in the studio itself.
//!
//! The module holds the part of the macro engine that belongs to the
//! studio: it starts and stops a recording, it fires a macro of the
//! store and it moves the running replay forward.  The state of the
//! macro engine itself lives in `dj/macros.rs`.

use std::path::{Path, PathBuf};

use super::macro_controls::{anchor_deck, apply_event};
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

        self.macros.begin_replay(id, tempo)?;
        self.notice = Some(format!(
            "The macro '{}' is replaying.",
            self.macros.replay_name().unwrap_or_default()
        ));
        Ok(())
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
        let due = self.macros.poll_due(delta);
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
