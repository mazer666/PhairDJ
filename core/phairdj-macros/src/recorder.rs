// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! recorder.rs — recording of the control changes of the user.
//!
//! Requirements: MACRO-001 (recording of control events), MACRO-003
//! (beat-relative anchoring).
//!
//! The recorder is the only place that knows how a raw control change
//! becomes an event:
//!
//!   * the time of the event is given in bars relative to the anchor, so
//!     that the macro keeps its musical position at another tempo,
//!   * the time never moves backwards (MACRO-001 criterion 2),
//!   * a value that did not change is not recorded twice (MACRO-001
//!     criterion 1 — the event list stays a list of movements).
//!
//! The recorder holds no device and no file.  The caller — the shell or
//! the engine bridge — feeds the control changes in and takes the macro
//! out when the recording stops.

use std::collections::HashMap;
use std::time::Instant;

use phairdj_core::TrackId;
use uuid::Uuid;

use crate::config::{bars_from_seconds, TIME_EPSILON, VALUE_EPSILON};
use crate::{Macro, MacroAnchor, MacroError, MacroEvent, Result};

/// The outcome of a single recording call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordOutcome {
    /// The control change was added to the recording.
    Recorded,
    /// The value had not changed; the event was dropped as redundant.
    Duplicate,
}

/// A running macro recording.
///
/// One recorder belongs to one recording session; stopping it produces
/// exactly one macro (MACRO-001 criterion 4).
#[derive(Debug)]
pub struct MacroRecorder {
    /// The identifier the finished macro will carry.
    id: String,
    /// The track pair the recording is bound to.
    tracks: [TrackId; 2],
    /// The position the recording is anchored to.
    anchor: MacroAnchor,
    /// The tempo of the anchored deck at the start of the recording.
    anchor_bpm: f32,
    /// The monotonic clock of the session.
    started_at: Instant,
    /// The time of the last recorded event, in bars.
    last_bar: f32,
    /// The last recorded value per channel, used to drop redundant events.
    last_values: HashMap<String, f32>,
    /// The recorded events.
    events: Vec<MacroEvent>,
}

impl MacroRecorder {
    /// Start a recording for a track pair.
    ///
    /// `anchor` is the position on the beatgrid the macro will be fired
    /// at, `anchor_bpm` the tempo of that deck.  The tempo is used by
    /// [`MacroRecorder::record_elapsed`], which derives the musical time
    /// from the monotonic clock.
    pub fn start(tracks: [TrackId; 2], anchor: MacroAnchor, anchor_bpm: f32) -> Result<Self> {
        if !(anchor_bpm.is_finite() && anchor_bpm > 0.0) {
            return Err(MacroError::InvalidTempo { bpm: anchor_bpm });
        }
        Ok(Self {
            id: format!("macro-{}", Uuid::new_v4()),
            tracks,
            anchor,
            anchor_bpm,
            started_at: Instant::now(),
            last_bar: 0.0,
            last_values: HashMap::new(),
            events: Vec::new(),
        })
    }

    /// The identifier the finished macro will carry.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The track pair the recording is bound to.
    pub fn tracks(&self) -> [TrackId; 2] {
        self.tracks
    }

    /// The position the recording is anchored to.
    pub fn anchor(&self) -> &MacroAnchor {
        &self.anchor
    }

    /// The tempo of the anchored deck at the start of the recording.
    pub fn anchor_bpm(&self) -> f32 {
        self.anchor_bpm
    }

    /// The events recorded so far.
    pub fn events(&self) -> &[MacroEvent] {
        &self.events
    }

    /// Whether the recording holds no event yet.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// The number of recorded events.
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// The musical time of the recording, in bars from the anchor.
    pub fn elapsed_bars(&self) -> f32 {
        bars_from_seconds(self.started_at.elapsed().as_secs_f32(), self.anchor_bpm)
    }

    /// Record a control change at a known musical time.
    ///
    /// `t_bar` is the position in bars relative to the anchor.  A time
    /// that lies before the last recorded event is pulled forward to it:
    /// the timestamps of a recording are monotonically non-decreasing
    /// (MACRO-001 criterion 2), and no change of the user is dropped.
    pub fn record(&mut self, channel: &str, value: f32, t_bar: f32) -> Result<RecordOutcome> {
        let channel = channel.trim();
        if channel.is_empty() {
            return Err(MacroError::EmptyChannel);
        }
        if !value.is_finite() {
            return Err(MacroError::InvalidValue {
                channel: channel.to_string(),
                value,
            });
        }
        if !t_bar.is_finite() {
            return Err(MacroError::InvalidTime { t_bar });
        }

        // A control that reports the same value again has not moved.
        if let Some(previous) = self.last_values.get(channel) {
            if (previous - value).abs() <= VALUE_EPSILON {
                return Ok(RecordOutcome::Duplicate);
            }
        }

        let t_bar = if t_bar + TIME_EPSILON < self.last_bar {
            self.last_bar
        } else {
            t_bar
        };

        self.events.push(MacroEvent::new(t_bar, channel, value));
        self.last_values.insert(channel.to_string(), value);
        self.last_bar = t_bar;
        Ok(RecordOutcome::Recorded)
    }

    /// Record a control change at the current musical time.
    ///
    /// The time comes from the monotonic clock of the session and the
    /// anchor tempo.  This is the path a live recording takes when no
    /// deck position is available.
    pub fn record_elapsed(&mut self, channel: &str, value: f32) -> Result<RecordOutcome> {
        let t_bar = self.elapsed_bars();
        self.record(channel, value, t_bar)
    }

    /// Record a control change at a time given in seconds since the start.
    pub fn record_after(
        &mut self,
        channel: &str,
        value: f32,
        elapsed_seconds: f32,
    ) -> Result<RecordOutcome> {
        let t_bar = bars_from_seconds(elapsed_seconds, self.anchor_bpm);
        self.record(channel, value, t_bar)
    }

    /// Stop the recording and build the macro.
    ///
    /// The macro carries the identifier of the session, the name the user
    /// gave it, the track pair, the anchor and the recorded events.
    pub fn finish(self, name: &str) -> Result<Macro> {
        let name = name.trim();
        if name.is_empty() {
            return Err(MacroError::EmptyName);
        }
        Ok(Macro::new(
            self.id,
            name,
            self.tracks,
            self.anchor,
            self.events,
        ))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use phairdj_core::types::Deck;

    use super::*;

    fn recorder() -> MacroRecorder {
        MacroRecorder::start(
            [TrackId::new(), TrackId::new()],
            MacroAnchor::bar(Deck::A, 0.0),
            120.0,
        )
        .expect("a valid tempo")
    }

    #[test]
    fn a_recorder_has_an_identifier_and_the_track_pair() {
        let tracks = [TrackId::new(), TrackId::new()];
        let recorder =
            MacroRecorder::start(tracks, MacroAnchor::bar(Deck::A, 0.0), 120.0).expect("start");
        assert!(!recorder.id().is_empty());
        assert_eq!(recorder.tracks(), tracks);
        assert!(recorder.is_empty());
    }

    #[test]
    fn two_recorders_have_different_identifiers() {
        let first = recorder();
        let second = recorder();
        assert_ne!(first.id(), second.id());
    }

    #[test]
    fn an_invalid_tempo_is_refused() {
        let error = MacroRecorder::start(
            [TrackId::new(), TrackId::new()],
            MacroAnchor::bar(Deck::A, 0.0),
            0.0,
        )
        .expect_err("a tempo of zero must be refused");
        assert!(matches!(error, MacroError::InvalidTempo { .. }));
    }

    #[test]
    fn a_recorded_change_becomes_an_event() {
        let mut recorder = recorder();
        let outcome = recorder
            .record("deck.A.fader", 0.5, 2.0)
            .expect("the event is recorded");
        assert_eq!(outcome, RecordOutcome::Recorded);
        assert_eq!(recorder.event_count(), 1);
        assert_eq!(recorder.events()[0].channel, "deck.A.fader");
        assert_eq!(recorder.events()[0].value, 0.5);
        assert_eq!(recorder.events()[0].t_bar, 2.0);
    }

    #[test]
    fn an_unchanged_value_is_not_recorded_twice() {
        let mut recorder = recorder();
        recorder.record("deck.A.fader", 0.5, 1.0).expect("first");
        let outcome = recorder
            .record("deck.A.fader", 0.5, 2.0)
            .expect("the second value is read");
        assert_eq!(outcome, RecordOutcome::Duplicate);
        assert_eq!(recorder.event_count(), 1);
    }

    #[test]
    fn a_value_within_the_epsilon_counts_as_unchanged() {
        let mut recorder = recorder();
        recorder.record("deck.A.fader", 0.5, 1.0).expect("first");
        let outcome = recorder
            .record("deck.A.fader", 0.5 + VALUE_EPSILON / 2.0, 2.0)
            .expect("the second value is read");
        assert_eq!(outcome, RecordOutcome::Duplicate);
        assert_eq!(recorder.event_count(), 1);
    }

    #[test]
    fn a_value_outside_the_epsilon_is_a_movement() {
        let mut recorder = recorder();
        recorder.record("deck.A.fader", 0.5, 1.0).expect("first");
        let outcome = recorder
            .record("deck.A.fader", 0.5 + VALUE_EPSILON * 10.0, 2.0)
            .expect("the second value is read");
        assert_eq!(outcome, RecordOutcome::Recorded);
        assert_eq!(recorder.event_count(), 2);
    }

    #[test]
    fn the_same_value_on_another_channel_is_recorded() {
        let mut recorder = recorder();
        recorder.record("deck.A.fader", 0.5, 1.0).expect("first");
        let outcome = recorder
            .record("deck.B.fader", 0.5, 1.0)
            .expect("the second channel is read");
        assert_eq!(outcome, RecordOutcome::Recorded);
        assert_eq!(recorder.event_count(), 2);
    }

    #[test]
    fn a_value_that_returns_to_an_earlier_one_is_a_movement() {
        let mut recorder = recorder();
        recorder.record("deck.A.fader", 0.5, 1.0).expect("first");
        recorder.record("deck.A.fader", 0.9, 2.0).expect("second");
        let outcome = recorder
            .record("deck.A.fader", 0.5, 3.0)
            .expect("the value comes back");
        assert_eq!(outcome, RecordOutcome::Recorded);
        assert_eq!(recorder.event_count(), 3);
    }

    #[test]
    fn the_event_times_never_move_backwards() {
        let mut recorder = recorder();
        recorder.record("deck.A.fader", 0.1, 4.0).expect("first");
        recorder.record("deck.A.fader", 0.2, 1.0).expect("second");
        assert_eq!(recorder.events()[0].t_bar, 4.0);
        assert_eq!(recorder.events()[1].t_bar, 4.0);
    }

    #[test]
    fn an_empty_channel_is_refused() {
        let mut recorder = recorder();
        let error = recorder.record("   ", 0.5, 1.0).expect_err("no channel");
        assert!(matches!(error, MacroError::EmptyChannel));
        assert_eq!(recorder.event_count(), 0);
    }

    #[test]
    fn a_value_that_is_not_a_number_is_refused() {
        let mut recorder = recorder();
        let error = recorder
            .record("deck.A.fader", f32::NAN, 1.0)
            .expect_err("not a number");
        assert!(matches!(error, MacroError::InvalidValue { .. }));
        assert_eq!(recorder.event_count(), 0);
    }

    #[test]
    fn a_time_that_is_not_a_number_is_refused() {
        let mut recorder = recorder();
        let error = recorder
            .record("deck.A.fader", 0.5, f32::INFINITY)
            .expect_err("not a number");
        assert!(matches!(error, MacroError::InvalidTime { .. }));
        assert_eq!(recorder.event_count(), 0);
    }

    #[test]
    fn the_elapsed_time_is_measured_on_a_monotonic_clock() {
        let mut recorder = recorder();
        let before = recorder.elapsed_bars();
        recorder.record("deck.A.fader", 0.5, 0.0).expect("first");
        let after = recorder.elapsed_bars();
        assert!(after >= before, "the clock must not run backwards");
    }

    #[test]
    fn a_recorded_elapsed_change_carries_the_musical_time() {
        let mut recorder = recorder();
        recorder
            .record_after("deck.A.fader", 0.5, 4.0)
            .expect("four seconds at 120 bpm are two bars");
        assert!((recorder.events()[0].t_bar - 2.0).abs() < 1.0e-4);
    }

    #[test]
    fn stopping_the_recorder_produces_one_macro() {
        let mut recorder = recorder();
        recorder.record("deck.A.fader", 0.5, 1.0).expect("first");
        let macro_ = recorder.finish("Beat Drop").expect("the macro is built");
        assert_eq!(macro_.name, "Beat Drop");
        assert_eq!(macro_.event_count(), 1);
        assert_eq!(macro_.schema_version, crate::SCHEMA_VERSION);
        assert!((macro_.duration_bars() - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn the_macro_keeps_the_anchor_of_the_recording() {
        let recorder = MacroRecorder::start(
            [TrackId::new(), TrackId::new()],
            MacroAnchor::phrase(Deck::B, "drop", 1.0),
            128.0,
        )
        .expect("start");
        let macro_ = recorder.finish("Drop").expect("the macro is built");
        assert_eq!(macro_.anchor.marker(), Some("drop"));
        assert_eq!(macro_.anchor.deck(), Deck::B);
    }

    #[test]
    fn a_macro_without_a_name_is_refused() {
        let recorder = recorder();
        let error = recorder.finish("   ").expect_err("no name");
        assert!(matches!(error, MacroError::EmptyName));
    }
}
