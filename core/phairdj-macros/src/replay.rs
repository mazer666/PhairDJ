// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! replay.rs — the beat-anchored replay of a macro.
//!
//! Requirements: MACRO-003 (beat-relative anchoring), MACRO-004 (the
//! scheduling of the replay, together with the engine), MACRO-007 (live
//! user override), MACRO-008 (fidelity of the replayed trajectory).
//!
//! The replay turns a macro into a stream of events for the current
//! musical position:
//!
//!   * the events are ordered deterministically — by time, then by
//!     channel, then by the order they were recorded in — so that two
//!     runs of the same macro emit the same sequence,
//!   * an event is due when the deck has reached its position in bars,
//!   * a channel the user grabs during the replay is taken away from the
//!     macro: the macro no longer drives it, the other channels continue
//!     (MACRO-007).
//!
//! The replay does not touch the audio device.  It answers the question
//! "which events are due now" — the engine schedules them on its own
//! clock (MACRO-004).

use std::collections::BTreeSet;

use crate::config::{bars_from_seconds, TIME_EPSILON};
use crate::{Macro, MacroError, MacroEvent, Result};

/// A running replay of a macro.
#[derive(Debug)]
pub struct MacroReplay {
    /// The macro that is replayed.
    macro_: Macro,
    /// The events of the macro, ordered for the replay.
    events: Vec<MacroEvent>,
    /// The tempo of the deck at the moment.
    tempo: f32,
    /// The index of the next event that has not been emitted yet.
    next_index: usize,
    /// The channels the user took over during the replay.
    overridden: BTreeSet<String>,
}

impl MacroReplay {
    /// Start the replay of a macro.
    ///
    /// `tempo` is the tempo of the deck the macro is replayed on.  The
    /// tempo is only used to convert a duration in seconds into a
    /// musical position; the events themselves are given in bars, so the
    /// macro keeps its musical position when the tempo changes.
    pub fn start(macro_: &Macro, tempo: f32) -> Result<Self> {
        if !(tempo.is_finite() && tempo > 0.0) {
            return Err(MacroError::InvalidTempo { bpm: tempo });
        }
        Ok(Self {
            macro_: macro_.clone(),
            events: ordered_events(macro_),
            tempo,
            next_index: 0,
            overridden: BTreeSet::new(),
        })
    }

    /// Start the replay and check that the macro fits into the track.
    ///
    /// `remaining_bars` is the time that is left on the deck.  A macro
    /// that outlives the track is refused with an error that names both
    /// durations (MACRO-008 criterion 4).
    pub fn start_with_remaining(macro_: &Macro, tempo: f32, remaining_bars: f32) -> Result<Self> {
        let replay = Self::start(macro_, tempo)?;
        if macro_.duration_bars() > remaining_bars + TIME_EPSILON {
            return Err(MacroError::MacroTooLong {
                macro_bars: macro_.duration_bars(),
                remaining_bars,
            });
        }
        Ok(replay)
    }

    /// The macro that is replayed.
    pub fn macro_ref(&self) -> &Macro {
        &self.macro_
    }

    /// The tempo of the deck at the moment.
    pub fn tempo(&self) -> f32 {
        self.tempo
    }

    /// Set the tempo of the deck.
    ///
    /// The macro stays aligned: the events are given in bars, so a change
    /// of the tempo changes the wall-clock time of the events, not their
    /// musical position (MACRO-003 criterion 2).
    pub fn set_tempo(&mut self, tempo: f32) -> Result<()> {
        if !(tempo.is_finite() && tempo > 0.0) {
            return Err(MacroError::InvalidTempo { bpm: tempo });
        }
        self.tempo = tempo;
        Ok(())
    }

    /// The events that are due at a musical position.
    ///
    /// `elapsed_bars` is the number of bars that have passed since the
    /// replay started.  The events are returned in the order they have to
    /// be handed to the engine.  Events of a channel the user has taken
    /// over are skipped.
    pub fn poll_bars(&mut self, elapsed_bars: f32) -> Vec<MacroEvent> {
        if !elapsed_bars.is_finite() {
            return Vec::new();
        }
        let mut due = Vec::new();
        while let Some(event) = self.events.get(self.next_index) {
            if event.t_bar > elapsed_bars + TIME_EPSILON {
                break;
            }
            if !self.is_overridden(&event.channel) {
                due.push(event.clone());
            }
            self.next_index += 1;
        }
        due
    }

    /// The events that are due after a duration in seconds.
    pub fn poll_seconds(&mut self, elapsed_seconds: f32) -> Vec<MacroEvent> {
        let bars = bars_from_seconds(elapsed_seconds, self.tempo);
        self.poll_bars(bars)
    }

    /// The events that are due after a number of beats.
    ///
    /// The beats are the musical position of the deck the macro runs
    /// on: they come from the playhead of the engine, not from the
    /// clock of the machine (MACRO-004).  The tempo of the replay is
    /// not needed for them — the events are given in bars.
    pub fn poll_beats(&mut self, elapsed_beats: f64) -> Vec<MacroEvent> {
        if !elapsed_beats.is_finite() {
            return Vec::new();
        }

        let bars = (elapsed_beats / crate::config::BEATS_PER_BAR as f64) as f32;
        self.poll_bars(bars.max(0.0))
    }

    /// Take a channel away from the macro.
    ///
    /// The user moved a control the macro drives: the macro stops driving
    /// that channel until the replay ends, the value the user set stays
    /// (MACRO-007).  The call reports whether the channel was newly taken
    /// over.
    pub fn override_channel(&mut self, channel: &str) -> bool {
        let channel = channel.trim();
        if channel.is_empty() {
            return false;
        }
        self.overridden.insert(channel.to_string())
    }

    /// Whether the macro no longer drives a channel.
    pub fn is_overridden(&self, channel: &str) -> bool {
        self.overridden.contains(channel.trim())
    }

    /// The channels the user has taken over, in a stable order.
    pub fn overridden_channels(&self) -> Vec<String> {
        self.overridden.iter().cloned().collect()
    }

    /// Whether every event of the macro has been emitted.
    pub fn is_finished(&self) -> bool {
        self.next_index >= self.events.len()
    }

    /// The number of events that have not been emitted yet.
    pub fn remaining(&self) -> usize {
        self.events.len().saturating_sub(self.next_index)
    }

    /// The musical position of the replay, in bars from the anchor.
    ///
    /// It is the time of the last event the replay has emitted; the
    /// position of the deck itself is known by the caller.
    pub fn position_bars(&self) -> f32 {
        self.events
            .get(self.next_index.saturating_sub(1))
            .map(|event| event.t_bar)
            .unwrap_or(0.0)
    }
}

/// Order the events of a macro for the replay.
///
/// The order is by time, then by channel, then by the order the events
/// were recorded in.  The sort is stable, so two events of the same
/// channel at the same time keep their recorded order.
fn ordered_events(macro_: &Macro) -> Vec<MacroEvent> {
    let mut events = macro_.events.clone();
    events.sort_by(|left, right| {
        left.t_bar
            .partial_cmp(&right.t_bar)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.channel.cmp(&right.channel))
    });
    events
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use phairdj_core::types::Deck;
    use phairdj_core::TrackId;

    use super::*;
    use crate::{MacroAnchor, MacroEvent};

    fn macro_with(events: Vec<MacroEvent>) -> Macro {
        Macro::new(
            "macro-1",
            "Beat Drop",
            [TrackId::new(), TrackId::new()],
            MacroAnchor::bar(Deck::A, 0.0),
            events,
        )
    }

    fn sample() -> Macro {
        macro_with(vec![
            MacroEvent::new(0.0, "deck.A.fader", 1.0),
            MacroEvent::new(2.0, "deck.B.fader", 0.0),
            MacroEvent::new(4.0, "deck.A.fader", 0.0),
        ])
    }

    #[test]
    fn no_event_is_due_before_its_time() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        // The event at the anchor is due at once.
        let due = replay.poll_bars(0.0);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].channel, "deck.A.fader");
        assert!(replay.poll_bars(1.9).is_empty());
    }

    #[test]
    fn the_event_at_the_current_position_is_due() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        let due = replay.poll_bars(2.0);
        assert_eq!(due.len(), 2);
        assert_eq!(due[0].channel, "deck.A.fader");
        assert_eq!(due[1].channel, "deck.B.fader");
    }

    #[test]
    fn an_event_is_emitted_only_once() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        assert_eq!(replay.poll_bars(2.0).len(), 2);
        assert!(replay.poll_bars(2.0).is_empty());
        assert_eq!(replay.poll_bars(4.0).len(), 1);
        assert!(replay.poll_bars(4.0).is_empty());
    }

    #[test]
    fn the_events_are_emitted_in_a_deterministic_order() {
        let macro_ = macro_with(vec![
            MacroEvent::new(1.0, "deck.B.fader", 0.0),
            MacroEvent::new(1.0, "deck.A.fader", 1.0),
            MacroEvent::new(0.5, "master.gain", 0.5),
        ]);
        let mut replay = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
        let due = replay.poll_bars(2.0);
        let channels: Vec<&str> = due.iter().map(|event| event.channel.as_str()).collect();
        assert_eq!(
            channels,
            vec!["master.gain", "deck.A.fader", "deck.B.fader"],
            "the order must not depend on the recording order"
        );
    }

    #[test]
    fn two_replays_of_the_same_macro_agree() {
        let macro_ = sample();
        let mut first = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
        let mut second = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
        assert_eq!(first.poll_bars(4.0), second.poll_bars(4.0));
    }

    #[test]
    fn a_replay_finishes_when_every_event_has_been_emitted() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        assert!(!replay.is_finished());
        replay.poll_bars(4.0);
        assert!(replay.is_finished());
        assert_eq!(replay.remaining(), 0);
    }

    #[test]
    fn a_replay_can_be_polled_in_seconds() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        // At 120 bpm four seconds are two bars.
        let due = replay.poll_seconds(4.0);
        assert_eq!(due.len(), 2);
    }

    #[test]
    fn a_faster_tempo_keeps_the_musical_position_of_the_events() {
        let macro_ = sample();
        let mut slow = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
        let mut fast = MacroReplay::start(&macro_, 132.0).expect("the replay starts");

        // The musical position is the same on both decks: the same events
        // are due at the same number of bars.
        assert_eq!(slow.poll_bars(2.0), fast.poll_bars(2.0));

        // Ten percent faster: the second bar is reached earlier in wall
        // clock time, so the event of the second bar comes earlier too.
        let mut slow_clock = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
        let mut fast_clock = MacroReplay::start(&macro_, 132.0).expect("the replay starts");
        assert_eq!(slow_clock.poll_seconds(3.64).len(), 1);
        assert_eq!(fast_clock.poll_seconds(3.64).len(), 2);
    }

    #[test]
    fn a_changed_tempo_does_not_change_the_events() {
        let macro_ = sample();
        let mut replay = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
        replay.set_tempo(140.0).expect("the tempo is set");
        assert_eq!(replay.tempo(), 140.0);
        let due = replay.poll_bars(2.0);
        assert_eq!(due.len(), 2);
    }

    #[test]
    fn an_invalid_tempo_is_refused() {
        let error = MacroReplay::start(&sample(), 0.0).expect_err("no tempo");
        assert!(matches!(error, MacroError::InvalidTempo { .. }));
    }

    #[test]
    fn a_user_override_stops_the_macro_from_driving_the_channel() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        assert!(replay.override_channel("deck.A.fader"));
        let due = replay.poll_bars(4.0);
        assert_eq!(due.len(), 1, "only the channel of deck B is driven");
        assert_eq!(due[0].channel, "deck.B.fader");
    }

    #[test]
    fn the_other_channels_continue_after_an_override() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        replay.override_channel("deck.A.fader");
        let due = replay.poll_bars(4.0);
        assert!(due.iter().any(|event| event.channel == "deck.B.fader"));
    }

    #[test]
    fn an_override_is_reported_only_once() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        assert!(replay.override_channel("deck.A.fader"));
        assert!(!replay.override_channel("deck.A.fader"));
    }

    #[test]
    fn the_overridden_channels_are_listed() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        replay.override_channel("deck.B.fader");
        replay.override_channel("deck.A.fader");
        assert_eq!(
            replay.overridden_channels(),
            vec!["deck.A.fader".to_string(), "deck.B.fader".to_string()]
        );
        assert!(replay.is_overridden("deck.A.fader"));
        assert!(!replay.is_overridden("master.gain"));
    }

    #[test]
    fn an_overridden_channel_stays_with_the_user_after_the_macro_ends() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        replay.override_channel("deck.A.fader");
        replay.poll_bars(4.0);
        assert!(replay.is_finished());
        assert!(replay.poll_bars(8.0).is_empty());
        assert!(replay.is_overridden("deck.A.fader"));
    }

    #[test]
    fn an_empty_channel_cannot_be_overridden() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        assert!(!replay.override_channel("  "));
        assert!(replay.overridden_channels().is_empty());
    }

    #[test]
    fn a_macro_that_outlives_the_track_is_refused() {
        let error = MacroReplay::start_with_remaining(&sample(), 120.0, 1.0)
            .expect_err("the macro does not fit");
        match error {
            MacroError::MacroTooLong {
                macro_bars,
                remaining_bars,
            } => {
                assert!((macro_bars - 4.0).abs() < 1.0e-6);
                assert!((remaining_bars - 1.0).abs() < 1.0e-6);
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn a_macro_that_fits_into_the_track_is_accepted() {
        let replay =
            MacroReplay::start_with_remaining(&sample(), 120.0, 8.0).expect("the macro fits");
        assert!(!replay.is_finished());
    }

    #[test]
    fn the_replay_knows_the_macro_it_replays() {
        let macro_ = sample();
        let replay = MacroReplay::start(&macro_, 120.0).expect("the replay starts");
        assert_eq!(replay.macro_ref().name, "Beat Drop");
        assert_eq!(replay.macro_ref().event_count(), 3);
    }

    #[test]
    fn the_position_follows_the_emitted_events() {
        let mut replay = MacroReplay::start(&sample(), 120.0).expect("the replay starts");
        assert_eq!(replay.position_bars(), 0.0);
        replay.poll_bars(2.0);
        assert!((replay.position_bars() - 2.0).abs() < 1.0e-6);
    }
}
