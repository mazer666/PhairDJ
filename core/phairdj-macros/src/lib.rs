// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-macros — Transition recording, editing, and automated replay.
//!
//! This crate implements the macro engine that allows recording user
//! control events (faders, EQs, stems) and replaying them beat-locked
//! to the audio engine.

use phairdj_core::{Result, TrackId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Macro {
    pub id: String,
    pub name: String,
    pub tracks: [TrackId; 2],
    pub events: Vec<MacroEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroEvent {
    /// Time in bars from the anchor point.
    pub t_bar: f32,
    /// Semantic channel name (e.g. "deck.A.fader").
    pub channel: String,
    /// Value (usually 0.0 to 1.0).
    pub value: f32,
}

/// Start recording a new macro for the given track pair.
pub fn record_start(_tracks: [TrackId; 2]) -> Result<String> {
    // Phase 2: Implement event capturing from the engine bridge.
    Ok("new-recorder-id".to_string())
}

/// Stop recording and save the macro.
pub fn record_stop(_recorder_id: &str, _name: &str) -> Result<Macro> {
    Err(phairdj_core::Error::other("Not implemented"))
}

pub mod recorder;
pub mod replay;
pub mod store;

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// A macro with the given events, used by the structural tests.
    fn macro_with_events(events: Vec<MacroEvent>) -> Macro {
        Macro {
            id: "macro-1".into(),
            name: "Beat Drop".into(),
            tracks: [TrackId::new(), TrackId::new()],
            events,
        }
    }

    #[test]
    fn record_start_returns_a_recorder_id() {
        let id = record_start([TrackId::new(), TrackId::new()]).expect("record_start");
        assert!(!id.is_empty(), "a recorder id must be returned");
    }

    #[test]
    fn record_stop_fails_while_the_recorder_is_a_placeholder() {
        // The event capture is a Phase 2 feature.  Until it exists, stopping
        // must fail loudly instead of returning an empty macro.
        let err = record_stop("recorder-1", "Beat Drop").expect_err("record_stop must fail");
        assert!(
            err.to_string().contains("Not implemented"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn a_macro_keeps_both_deck_tracks() {
        let first = TrackId::new();
        let second = TrackId::new();
        let recorded = Macro {
            id: "macro-1".into(),
            name: "Beat Drop".into(),
            tracks: [first, second],
            events: Vec::new(),
        };
        assert_eq!(recorded.tracks[0], first);
        assert_eq!(recorded.tracks[1], second);
    }

    #[test]
    fn a_macro_event_keeps_its_channel_and_value() {
        let event = MacroEvent {
            t_bar: 4.0,
            channel: "deck.A.fader".into(),
            value: 0.75,
        };
        assert_eq!(event.t_bar, 4.0);
        assert_eq!(event.channel, "deck.A.fader");
        assert_eq!(event.value, 0.75);
    }

    #[test]
    fn the_events_keep_their_order() {
        let recorded = macro_with_events(vec![
            MacroEvent {
                t_bar: 0.0,
                channel: "deck.A.fader".into(),
                value: 1.0,
            },
            MacroEvent {
                t_bar: 4.0,
                channel: "deck.B.fader".into(),
                value: 0.0,
            },
        ]);
        assert_eq!(recorded.events.len(), 2);
        assert_eq!(recorded.events[0].channel, "deck.A.fader");
        assert_eq!(recorded.events[1].channel, "deck.B.fader");
        assert!(recorded.events[0].t_bar < recorded.events[1].t_bar);
    }

    #[test]
    fn a_cloned_event_keeps_its_values() {
        let event = MacroEvent {
            t_bar: 8.0,
            channel: "master.gain".into(),
            value: 0.5,
        };
        let clone = event.clone();
        assert_eq!(clone.t_bar, event.t_bar);
        assert_eq!(clone.channel, event.channel);
        assert_eq!(clone.value, event.value);
    }

    #[test]
    fn a_cloned_macro_keeps_its_events() {
        let recorded = macro_with_events(vec![MacroEvent {
            t_bar: 2.0,
            channel: "deck.A.eq.low".into(),
            value: 0.25,
        }]);
        let clone = recorded.clone();
        assert_eq!(clone.name, recorded.name);
        assert_eq!(clone.events.len(), 1);
        assert_eq!(clone.events[0].channel, "deck.A.eq.low");
    }
}
