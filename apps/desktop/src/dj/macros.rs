// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666

//! dj/macros.rs — the transition macros of the studio.
//!
//! Requirements: MACRO-001 (recording of the control changes),
//! MACRO-002 (the store of the macros), MACRO-003 (beat-relative
//! anchoring) and MACRO-007 (the live override of the user).
//!
//! The module owns three things:
//!
//!   * the recorder, which listens to the control changes of the user
//!     and turns them into a beat-relative event list,
//!   * the replay, which answers which events are due at the current
//!     musical position and hands them to the studio,
//!   * the store, which keeps the macros of the user as plain JSON
//!     documents in the application-support area.
//!
//! The macro drives the very controls the user drives: the events of a
//! replay go through the same handlers as the messages of the
//! interface, so the engine and the interface never disagree about the
//! state of the mixer (MACRO-008).  The names of the channels and the
//! way an event reaches the studio live in `macro_controls`.

use std::path::PathBuf;
use std::time::Instant;

use iced::Task;
use phairdj_core::TrackId;
use phairdj_macros::{
    bars_from_seconds, Macro, MacroAnchor, MacroEvent, MacroRecorder, MacroReplay, MacroStore,
    MacroSummary, SampleClock,
};

use super::macro_controls::deck_of;
use super::macro_transition::ReplayAnchor;
use super::{DjMessage, DjState};

// ---------------------------------------------------------------------------
// The state
// ---------------------------------------------------------------------------

/// The state of the macro engine of the studio.
///
/// The state holds the store of the macros, the running recording and
/// the running replay.  It never holds a value of the mixer itself:
/// the events of a replay are handed to the studio, which applies them
/// to the decks and to the engine.
#[derive(Debug)]
pub struct MacroState {
    /// The directory the macros live in.
    ///
    /// The directory is empty until the application names it; the
    /// studio then uses the directory of the application-support area.
    root: Option<PathBuf>,
    /// The store of the macros.
    store: Option<MacroStore>,
    /// The running recording.
    recorder: Option<MacroRecorder>,
    /// The running replay.
    replay: Option<MacroReplay>,
    /// The macros of the store, as the list of the interface shows them.
    saved_macros: Vec<MacroSummary>,
    /// The seconds the running replay has been going.
    replay_elapsed_seconds: f32,
    /// The bars the running replay has come to.
    ///
    /// The number comes from the clock of the deck the replay is
    /// anchored to; it is the musical position of the replay and not
    /// the length of the tick (MACRO-004).
    replay_elapsed_bars: f32,
    /// The deck the running replay is anchored to.
    ///
    /// The anchor names the deck whose playhead carries the replay and
    /// the frame the replay started at.  Without an anchor the replay
    /// follows the wall clock of the machine.
    replay_anchor: Option<ReplayAnchor>,
    /// True while the events of a macro are applied to the studio.
    ///
    /// The flag keeps the events of the macro out of the recorder and
    /// out of the override: a macro must not take a channel away from
    /// itself.
    applying: bool,
    /// True when the running replay has emitted every event.
    replay_finished: bool,
    /// The number of recordings of this session.
    ///
    /// The number names the macros the studio saves: the first macro of
    /// a session is "Macro 1".
    recorded_macros: u32,
    /// The name the user gave to the macro that is recorded.
    ///
    /// The name is empty while the user writes none; the macro is then
    /// named by the studio ("Macro N").
    macro_name_input: String,
    /// The clock of the studio, used for the length of the tick.
    last_tick: Instant,
}

impl MacroState {
    /// The state of a studio that has not recorded a macro yet.
    pub fn new() -> Self {
        Self {
            root: None,
            store: None,
            recorder: None,
            replay: None,
            saved_macros: Vec::new(),
            replay_elapsed_seconds: 0.0,
            replay_elapsed_bars: 0.0,
            replay_anchor: None,
            applying: false,
            replay_finished: false,
            recorded_macros: 0,
            macro_name_input: String::new(),
            last_tick: Instant::now(),
        }
    }

    /// Name the directory the macros live in.
    ///
    /// The application names the directory of its own user-data area;
    /// the tests name a temporary directory, so that no test ever
    /// touches a real user path.
    pub fn set_root(&mut self, root: PathBuf) {
        self.root = Some(root);
        self.store = None;
    }

    /// True while a recording runs.
    pub fn is_recording(&self) -> bool {
        self.recorder.is_some()
    }

    /// True while a macro is replayed.
    pub fn is_replaying(&self) -> bool {
        self.replay.is_some()
    }

    /// True when the running replay has emitted every event.
    pub fn is_replay_finished(&self) -> bool {
        self.replay_finished
    }

    /// The macros of the store.
    pub fn saved_macros(&self) -> &[MacroSummary] {
        &self.saved_macros
    }

    /// The name of the macro that is replayed.
    pub fn replay_name(&self) -> Option<&str> {
        self.replay
            .as_ref()
            .map(|replay| replay.macro_ref().name.as_str())
    }

    /// The identifier of the macro that is replayed.
    pub fn replay_id(&self) -> Option<&str> {
        self.replay
            .as_ref()
            .map(|replay| replay.macro_ref().id.as_str())
    }

    /// How far the running replay has come, 0.0 … 1.0.
    ///
    /// The progress is the musical position of the replay divided by
    /// the length of the macro, so the bar of the interface moves with
    /// the tempo of the deck (MACRO-004).
    pub fn replay_progress(&self) -> f32 {
        let Some(replay) = self.replay.as_ref() else {
            return 0.0;
        };

        if replay.is_finished() {
            return 1.0;
        }

        let duration = replay.macro_ref().duration_bars();
        if duration <= 0.0 {
            return 0.0;
        }

        (self.replay_elapsed_bars / duration).clamp(0.0, 1.0)
    }

    /// The number of events of the macro that have not been emitted yet.
    pub fn replay_remaining(&self) -> usize {
        self.replay.as_ref().map_or(0, MacroReplay::remaining)
    }

    /// The channels the user has taken over during the replay.
    ///
    /// The list is the visible proof of the live override (MACRO-007):
    /// a channel in the list is driven by the user, not by the macro.
    pub fn overridden_channels(&self) -> Vec<String> {
        self.replay
            .as_ref()
            .map(MacroReplay::overridden_channels)
            .unwrap_or_default()
    }

    /// The seconds between the last tick and now.
    ///
    /// The clock is the monotonic clock of the studio, so the length of
    /// the tick does not depend on the load of the machine.
    pub fn tick_delta(&mut self) -> f32 {
        let now = Instant::now();
        let delta = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        delta
    }

    /// The name the next macro gets.
    fn next_name(&self) -> String {
        format!("Macro {}", self.recorded_macros + 1)
    }

    /// The name the user gave to the macro that is recorded.
    pub fn macro_name_input(&self) -> &str {
        &self.macro_name_input
    }

    /// Write the name the user gave to the macro that is recorded.
    pub fn set_macro_name_input(&mut self, name: String) {
        self.macro_name_input = name;
    }

    /// The name the macro that is recorded gets.
    ///
    /// The name the user typed wins; a name that is empty or only holds
    /// spaces leaves the name to the studio ("Macro N").
    pub fn recording_name(&self) -> String {
        let typed = self.macro_name_input.trim();

        if typed.is_empty() {
            self.next_name()
        } else {
            typed.to_string()
        }
    }

    /// Forget the name the user gave.
    ///
    /// The name is forgotten when the macro is saved: the next recording
    /// starts with an empty name again.
    pub fn clear_macro_name_input(&mut self) {
        self.macro_name_input.clear();
    }

    /// Open the store of the macros.
    ///
    /// The store lives in the application-support area.  When that area
    /// cannot be used, the macros of the session go into a private
    /// directory of the temporary area, so that the recorder keeps
    /// working and the user does not lose the session.
    fn open_store(&self) -> Result<MacroStore, String> {
        let root = match self.root.clone() {
            Some(root) => root,
            None => MacroStore::default_root()
                .map_err(|error| format!("The directory of the macros is unknown ({error})."))?,
        };

        match MacroStore::new(&root) {
            Ok(store) => Ok(store),
            Err(error) => {
                let fallback =
                    std::env::temp_dir().join(format!("phairdj-macros-{}", std::process::id()));
                MacroStore::new(&fallback).map_err(|fallback_error| {
                    format!(
                        "The macro store could not be opened ({error}); \
                         the temporary fallback failed too ({fallback_error})."
                    )
                })
            }
        }
    }

    /// The store of the macros, opened when it is needed.
    fn store(&mut self) -> Result<&MacroStore, String> {
        if self.store.is_none() {
            let store = self.open_store()?;
            self.store = Some(store);
        }

        match self.store.as_ref() {
            Some(store) => Ok(store),
            None => Err("The macro store is not available.".to_string()),
        }
    }

    /// Read the list of the macros of the store.
    pub fn refresh_saved(&mut self) -> Result<(), String> {
        let summaries = {
            let store = self.store()?;
            store.list().map_err(|error| error.to_string())?
        };
        self.saved_macros = summaries;
        Ok(())
    }

    /// Start a recording.
    ///
    /// The recorder is anchored to the deck of the anchor: the deck
    /// that plays and knows its tempo, or the first deck that knows its
    /// tempo.
    pub fn begin_recording(
        &mut self,
        anchor: Option<(u32, f32)>,
        tracks: [Option<TrackId>; 2],
    ) -> Result<(), String> {
        if self.recorder.is_some() {
            return Err("A recording is already running.".to_string());
        }

        if self.replay.is_some() {
            return Err("A macro is replaying; stop it before recording.".to_string());
        }

        let Some((deck_index, bpm)) = anchor else {
            return Err(
                "The tempo of the deck is not known; the macro cannot be recorded.".to_string(),
            );
        };

        let deck = deck_of(deck_index);
        let anchor = MacroAnchor::bar(deck, 0.0);
        let tracks = [tracks[0].unwrap_or_default(), tracks[1].unwrap_or_default()];

        let recorder =
            MacroRecorder::start(tracks, anchor, bpm).map_err(|error| error.to_string())?;
        self.recorder = Some(recorder);
        self.replay_elapsed_seconds = 0.0;
        self.replay_finished = false;
        Ok(())
    }

    /// Stop the recording and save the macro in the store.
    pub fn end_recording(&mut self, name: &str) -> Result<MacroSummary, String> {
        let recorder = self
            .recorder
            .take()
            .ok_or_else(|| "No recording is running.".to_string())?;

        let macro_ = recorder.finish(name).map_err(|error| error.to_string())?;

        if macro_.event_count() == 0 {
            return Err("The recording holds no event; nothing was saved.".to_string());
        }

        let summary = {
            let store = self.store()?;
            store.save(&macro_).map_err(|error| error.to_string())?;
            MacroSummary {
                id: macro_.id.clone(),
                name: macro_.name.clone(),
                duration_bars: macro_.duration_bars(),
                event_count: macro_.event_count(),
            }
        };

        self.recorded_macros += 1;
        self.refresh_saved()?;
        Ok(summary)
    }

    /// Start the replay of a macro of the store on the clock of a deck.
    ///
    /// The anchor names the deck whose playhead carries the replay and
    /// the frame the replay starts at (MACRO-004).  Without an anchor
    /// the replay follows the wall clock of the machine.
    pub fn begin_replay_anchored(
        &mut self,
        id: &str,
        tempo: f32,
        anchor: Option<ReplayAnchor>,
    ) -> Result<(), String> {
        if self.recorder.is_some() {
            return Err("A recording is running; stop it before the replay.".to_string());
        }

        let macro_ = {
            let store = self.store()?;
            store.load(id).map_err(|error| error.to_string())?
        };

        self.start_replay_of(&macro_, tempo, anchor)
    }

    /// Start the replay of a macro the studio built itself.
    ///
    /// The built-in transitions do not come from the store of the user;
    /// they are built when the DJ presses their button (MACRO-005).
    pub(super) fn start_replay_of(
        &mut self,
        macro_: &Macro,
        tempo: f32,
        anchor: Option<ReplayAnchor>,
    ) -> Result<(), String> {
        let replay = MacroReplay::start(macro_, tempo).map_err(|error| error.to_string())?;

        self.replay = Some(replay);
        self.replay_elapsed_seconds = 0.0;
        self.replay_elapsed_bars = 0.0;
        self.replay_anchor = anchor;
        self.replay_finished = false;
        self.last_tick = Instant::now();
        Ok(())
    }

    /// Stop the running replay.
    pub fn end_replay(&mut self) {
        self.replay = None;
        self.replay_elapsed_seconds = 0.0;
        self.replay_elapsed_bars = 0.0;
        self.replay_anchor = None;
        self.replay_finished = false;
    }

    /// The deck the running replay is anchored to.
    pub fn replay_anchor(&self) -> Option<ReplayAnchor> {
        self.replay_anchor
    }

    /// Remove a macro from the store.
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        {
            let store = self.store()?;
            store.delete(id).map_err(|error| error.to_string())?;
        }

        if self.replay_id() == Some(id) {
            self.end_replay();
        }

        self.refresh_saved()
    }

    /// The events of the running replay that are due.
    ///
    /// The musical position of the replay comes from the clock of the
    /// deck it is anchored to, so that a late tick or a busy machine
    /// cannot move a macro off the beat (MACRO-004).  Only when the
    /// deck does not play any more does the replay fall back to the
    /// wall clock of the machine.
    pub fn poll_due(&mut self, delta_seconds: f32, clock: Option<SampleClock>) -> Vec<MacroEvent> {
        if self.replay.is_none() {
            return Vec::new();
        }

        // The wall clock runs in every case: it is the fallback when
        // the deck of the anchor stops playing.
        self.replay_elapsed_seconds += delta_seconds.max(0.0);

        let elapsed_bars = match (self.replay_anchor, clock) {
            (Some(anchor), Some(clock)) => {
                // The tempo of the deck is the tempo of the replay: the
                // events keep their musical position when the DJ moves
                // the pitch fader.
                if let Some(replay) = self.replay.as_mut() {
                    let _ = replay.set_tempo(clock.bpm);
                }
                clock.bars_elapsed(anchor.frame).max(0.0) as f32
            }
            _ => bars_from_seconds(self.replay_elapsed_seconds, self.replay_tempo()),
        };

        self.replay_elapsed_bars = elapsed_bars;

        let Some(replay) = self.replay.as_mut() else {
            return Vec::new();
        };

        let due = replay.poll_bars(elapsed_bars);
        if replay.is_finished() {
            self.replay_finished = true;
        }
        due
    }

    /// The tempo of the running replay.
    fn replay_tempo(&self) -> f32 {
        self.replay
            .as_ref()
            .map(MacroReplay::tempo)
            .unwrap_or(120.0)
    }

    /// The event of the user on a channel the macro drives.
    ///
    /// While a recording runs the change is written into the event
    /// list; while a macro is replayed the channel is taken away from
    /// the macro, so the user has the control of it (MACRO-007).
    pub fn note_control(&mut self, channel: &str, value: f32) -> Option<String> {
        if self.applying {
            return None;
        }

        if let Some(recorder) = self.recorder.as_mut() {
            if let Err(error) = recorder.record_elapsed(channel, value) {
                return Some(error.to_string());
            }
        }

        if let Some(replay) = self.replay.as_mut() {
            replay.override_channel(channel);
        }

        None
    }

    /// Mark the beginning of the application of the events of a macro.
    pub fn begin_applying(&mut self) {
        self.applying = true;
    }

    /// Mark the end of the application of the events of a macro.
    pub fn end_applying(&mut self) {
        self.applying = false;
    }
}

impl Default for MacroState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// The helpers
// ---------------------------------------------------------------------------

/// Answer a message of the macro engine.
///
/// The messages of the macros are answered by the studio itself: the
/// studio owns the recorder, the replay and the store (MACRO-001).
pub(super) fn handle(state: &mut DjState, message: DjMessage) -> Task<DjMessage> {
    match message {
        DjMessage::StartMacroRecord => state.start_macro_record(),
        DjMessage::StopMacroRecord => state.stop_macro_record(),
        DjMessage::MacroNameChanged(name) => state.set_macro_name(name),
        DjMessage::StartMacroReplay(id) => state.start_macro_replay(&id),
        DjMessage::StopMacroReplay => state.stop_macro_replay(),
        DjMessage::DeleteMacro(id) => state.delete_macro(&id),
        DjMessage::StartMacroReplayForAgent { id, deck, outcome } => {
            let result = state.start_macro_replay_for_agent(&id, deck);
            let mut slot = outcome.lock().unwrap_or_else(|error| error.into_inner());
            *slot = Some(result);
        }
        DjMessage::RefreshMacroList => state.refresh_macro_list(),
        _ => {}
    }

    Task::none()
}
