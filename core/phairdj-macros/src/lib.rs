// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-macros — transition recording, beat-anchored replay and the
//! portable macro store.
//!
//! The crate is the pure part of the macro engine: it records the control
//! changes of the user, converts them into a beat-relative event list,
//! replays that list against the deck position, and keeps the result as a
//! plain JSON document the user can read and edit outside the application.
//!
//! Requirements:
//!   - MACRO-001 — recording of control events
//!   - MACRO-002 — macro storage format
//!   - MACRO-003 — beat-relative anchoring
//!   - MACRO-004 — the replay follows the clock of the deck
//!   - MACRO-005 — the built-in transition modes
//!   - MACRO-007 — live user override
//!   - MACRO-008 — fidelity and portability
//!
//! What this crate deliberately does **not** do: it does not touch the
//! audio device.  The replay produces the events and their musical
//! position; the engine schedules them on its own clock (MACRO-004).
//!
//! The musical position of a replay can be read from the wall clock of
//! the machine or from the samples of the engine.  The second way is
//! the one the studio uses: `clock::beats_elapsed_from_frames` counts
//! the beats between two positions of a playhead, so that a macro
//! stays on the beat of the deck even when the tick of the interface
//! is late or the DJ moves the pitch fader (MACRO-004).

use phairdj_core::types::Deck;
use phairdj_core::TrackId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod clock;
pub mod config;
pub mod document;
pub mod recorder;
pub mod replay;
pub mod store;
pub mod transition;

pub use clock::{beats_elapsed_from_frames, SampleClock};
pub use config::{
    bars_from_seconds, seconds_from_bars, BEATS_PER_BAR, SCHEMA_VERSION, VALUE_EPSILON,
};
pub use document::{parse_macro, render_macro};
pub use recorder::{MacroRecorder, RecordOutcome};
pub use replay::MacroReplay;
pub use store::{MacroStore, MacroSummary};
pub use transition::{build_transition_macro, TransitionMacro, TransitionMode};

/// The result alias of this crate.
pub type Result<T> = std::result::Result<T, MacroError>;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Every error the macro engine can report.
///
/// The variants are named, because MACRO-002 and MACRO-003 ask for a
/// refusal that the user can understand: an unknown schema version, an
/// anchor that cannot be resolved, a macro that is not in the store.
#[derive(Debug, Error)]
pub enum MacroError {
    /// The macro is not in the store.
    #[error("macro '{id}' was not found in '{root}'")]
    NotFound { id: String, root: String },

    /// The document declares a schema version this build does not know.
    #[error("macro schema version {found} is newer than the supported version {supported}")]
    UnsupportedVersion { found: u32, supported: u32 },

    /// The document declares a schema version this build cannot migrate.
    #[error(
        "macro schema version {found} cannot be migrated to the supported version {supported}"
    )]
    MigrationUnavailable { found: u32, supported: u32 },

    /// The document does not carry a schema version at all.
    #[error("the macro document does not declare a schema_version")]
    MissingSchemaVersion,

    /// The schema version is not a number.
    #[error("the macro document declares a schema_version that is not a number")]
    InvalidSchemaVersion,

    /// The identifier cannot be used as a file name.
    #[error("'{id}' is not a valid macro identifier")]
    InvalidMacroId { id: String },

    /// The macro name is empty.
    #[error("the macro name must not be empty")]
    EmptyName,

    /// The control channel has no name.
    #[error("the control channel must have a name")]
    EmptyChannel,

    /// The control value is not a finite number.
    #[error("the value {value} on channel '{channel}' is not a finite number")]
    InvalidValue { channel: String, value: f32 },

    /// The event time is not a finite number of bars.
    #[error("the event time {t_bar} is not a finite number of bars")]
    InvalidTime { t_bar: f32 },

    /// The anchor tempo is not usable.
    #[error("the anchor tempo {bpm} must be a finite number greater than zero")]
    InvalidTempo { bpm: f32 },

    /// The macro is longer than the time that is left on the deck.
    #[error("the macro lasts {macro_bars} bars, but only {remaining_bars} bars are left")]
    MacroTooLong {
        macro_bars: f32,
        remaining_bars: f32,
    },

    /// A symbolic link stands in the place of a macro file.
    #[error("'{path}' is a symbolic link; refusing to use it")]
    SymlinkRefused { path: String },

    /// An error reported by the core crate.
    #[error("the core reported an error: {0}")]
    Core(String),

    /// An I/O operation failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// A JSON error.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

impl From<MacroError> for phairdj_core::Error {
    fn from(error: MacroError) -> Self {
        phairdj_core::Error::other(error.to_string())
    }
}

impl From<phairdj_core::Error> for MacroError {
    fn from(error: phairdj_core::Error) -> Self {
        MacroError::Core(error.to_string())
    }
}

// ---------------------------------------------------------------------------
// The macro
// ---------------------------------------------------------------------------

/// A recorded transition.
///
/// The struct is also the storage format: it is written to disk as a plain
/// JSON document with the fields `schema_version`, `id`, `name`, `tracks`,
/// `anchor`, `duration_bars` and `events` (MACRO-002).  A user can read
/// the document, change a value in a text editor and import it again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Macro {
    /// The version of the storage schema the document belongs to.
    pub schema_version: u32,
    /// The identifier of the macro.  It is also the name of its file.
    pub id: String,
    /// The name the user gave the macro.
    pub name: String,
    /// The track pair the macro is bound to (MACRO-002 criterion 4).
    pub tracks: [TrackId; 2],
    /// The position on the beatgrid the macro is anchored to (MACRO-003).
    pub anchor: MacroAnchor,
    /// The length of the macro in bars.
    pub duration_bars: f32,
    /// The recorded events, ordered by time.
    pub events: Vec<MacroEvent>,
}

impl Macro {
    /// Build a macro from its parts.
    ///
    /// The schema version is set to the current one and the duration is
    /// derived from the events, so that the document is consistent from
    /// the first moment.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        tracks: [TrackId; 2],
        anchor: MacroAnchor,
        events: Vec<MacroEvent>,
    ) -> Self {
        let mut macro_ = Self {
            schema_version: SCHEMA_VERSION,
            id: id.into(),
            name: name.into(),
            tracks,
            anchor,
            duration_bars: 0.0,
            events,
        };
        macro_.recompute_duration();
        macro_
    }

    /// Recompute the duration from the events and return it.
    ///
    /// The duration is the time of the last event: the macro is over when
    /// its last event has been replayed.
    pub fn recompute_duration(&mut self) -> f32 {
        self.duration_bars = self
            .events
            .iter()
            .map(|event| event.t_bar)
            .fold(0.0_f32, f32::max);
        self.duration_bars
    }

    /// The length of the macro in bars.
    pub fn duration_bars(&self) -> f32 {
        self.duration_bars
    }

    /// The number of recorded events.
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// The channels the macro drives, in the order of their first use.
    pub fn channels(&self) -> Vec<String> {
        let mut channels: Vec<String> = Vec::new();
        for event in &self.events {
            if !channels.iter().any(|known| known == &event.channel) {
                channels.push(event.channel.clone());
            }
        }
        channels
    }

    /// The last value the macro sets on a channel.
    pub fn last_value(&self, channel: &str) -> Option<f32> {
        self.events
            .iter()
            .rev()
            .find(|event| event.channel == channel)
            .map(|event| event.value)
    }
}

/// One recorded control change.
///
/// The time is given in bars relative to the anchor of the macro, so that
/// the event keeps its musical position when the deck runs at another
/// tempo (MACRO-001 criterion 3, MACRO-003).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroEvent {
    /// The time of the event in bars from the anchor.
    pub t_bar: f32,
    /// The semantic channel name, for example `deck.0.fader`.
    pub channel: String,
    /// The value the control was set to.
    pub value: f32,
}

impl MacroEvent {
    /// Build an event.
    pub fn new(t_bar: f32, channel: impl Into<String>, value: f32) -> Self {
        Self {
            t_bar,
            channel: channel.into(),
            value,
        }
    }
}

/// The position on the beatgrid a macro is anchored to.
///
/// MACRO-003 asks for a deck reference plus a bar offset, or a phrase
/// reference plus an offset.  Both forms are kept, because a phrase
/// marker survives a tempo change better than a plain bar number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MacroAnchor {
    /// The anchor is a bar offset on the beatgrid of a deck.
    Bar {
        /// The deck the anchor belongs to.
        deck: Deck,
        /// The position of the anchor in bars from the start of the track.
        bar_offset: f32,
    },
    /// The anchor is a phrase marker of the current analysis.
    Phrase {
        /// The deck the anchor belongs to.
        deck: Deck,
        /// The name of the phrase marker.
        marker: String,
        /// The offset from the marker in bars.
        bar_offset: f32,
    },
}

impl MacroAnchor {
    /// An anchor on a bar of a deck.
    pub fn bar(deck: Deck, bar_offset: f32) -> Self {
        Self::Bar { deck, bar_offset }
    }

    /// An anchor on a phrase marker of a deck.
    pub fn phrase(deck: Deck, marker: impl Into<String>, bar_offset: f32) -> Self {
        Self::Phrase {
            deck,
            marker: marker.into(),
            bar_offset,
        }
    }

    /// The deck the anchor belongs to.
    pub fn deck(&self) -> Deck {
        match self {
            Self::Bar { deck, .. } | Self::Phrase { deck, .. } => *deck,
        }
    }

    /// The offset of the anchor in bars.
    pub fn bar_offset(&self) -> f32 {
        match self {
            Self::Bar { bar_offset, .. } | Self::Phrase { bar_offset, .. } => *bar_offset,
        }
    }

    /// The phrase marker of the anchor, if it has one.
    pub fn marker(&self) -> Option<&str> {
        match self {
            Self::Bar { .. } => None,
            Self::Phrase { marker, .. } => Some(marker),
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn macro_with_events(events: Vec<MacroEvent>) -> Macro {
        Macro::new(
            "macro-1",
            "Beat Drop",
            [TrackId::new(), TrackId::new()],
            MacroAnchor::bar(Deck::A, 16.0),
            events,
        )
    }

    #[test]
    fn a_macro_keeps_both_deck_tracks() {
        let first = TrackId::new();
        let second = TrackId::new();
        let recorded = Macro::new(
            "macro-1",
            "Beat Drop",
            [first, second],
            MacroAnchor::bar(Deck::A, 0.0),
            Vec::new(),
        );
        assert_eq!(recorded.tracks[0], first);
        assert_eq!(recorded.tracks[1], second);
    }

    #[test]
    fn a_macro_event_keeps_its_channel_and_value() {
        let event = MacroEvent::new(4.0, "deck.A.fader", 0.75);
        assert_eq!(event.t_bar, 4.0);
        assert_eq!(event.channel, "deck.A.fader");
        assert_eq!(event.value, 0.75);
    }

    #[test]
    fn the_events_keep_their_order() {
        let recorded = macro_with_events(vec![
            MacroEvent::new(0.0, "deck.A.fader", 1.0),
            MacroEvent::new(4.0, "deck.B.fader", 0.0),
        ]);
        assert_eq!(recorded.events.len(), 2);
        assert_eq!(recorded.events[0].channel, "deck.A.fader");
        assert_eq!(recorded.events[1].channel, "deck.B.fader");
        assert!(recorded.events[0].t_bar < recorded.events[1].t_bar);
    }

    #[test]
    fn a_cloned_macro_keeps_its_events() {
        let recorded = macro_with_events(vec![MacroEvent::new(2.0, "deck.A.eq.low", 0.25)]);
        let clone = recorded.clone();
        assert_eq!(clone.name, recorded.name);
        assert_eq!(clone.events.len(), 1);
        assert_eq!(clone.events[0].channel, "deck.A.eq.low");
    }

    #[test]
    fn a_new_macro_carries_the_current_schema_version() {
        let recorded = macro_with_events(Vec::new());
        assert_eq!(recorded.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn the_duration_is_the_time_of_the_last_event() {
        let recorded = macro_with_events(vec![
            MacroEvent::new(0.0, "deck.A.fader", 1.0),
            MacroEvent::new(7.5, "deck.B.fader", 0.0),
        ]);
        assert!((recorded.duration_bars() - 7.5).abs() < 1.0e-6);
    }

    #[test]
    fn an_empty_macro_has_no_duration() {
        let recorded = macro_with_events(Vec::new());
        assert_eq!(recorded.duration_bars(), 0.0);
        assert_eq!(recorded.event_count(), 0);
    }

    #[test]
    fn the_channels_are_listed_once_in_the_order_of_their_first_use() {
        let recorded = macro_with_events(vec![
            MacroEvent::new(0.0, "deck.A.fader", 1.0),
            MacroEvent::new(1.0, "deck.B.fader", 1.0),
            MacroEvent::new(2.0, "deck.A.fader", 0.0),
        ]);
        assert_eq!(recorded.channels(), vec!["deck.A.fader", "deck.B.fader"]);
    }

    #[test]
    fn the_last_value_of_a_channel_is_found() {
        let recorded = macro_with_events(vec![
            MacroEvent::new(0.0, "deck.A.fader", 1.0),
            MacroEvent::new(1.0, "deck.A.fader", 0.25),
        ]);
        assert_eq!(recorded.last_value("deck.A.fader"), Some(0.25));
        assert_eq!(recorded.last_value("deck.B.fader"), None);
    }

    #[test]
    fn a_bar_anchor_knows_its_deck_and_offset() {
        let anchor = MacroAnchor::bar(Deck::B, 32.0);
        assert_eq!(anchor.deck(), Deck::B);
        assert!((anchor.bar_offset() - 32.0).abs() < 1.0e-6);
        assert_eq!(anchor.marker(), None);
    }

    #[test]
    fn a_phrase_anchor_knows_its_marker() {
        let anchor = MacroAnchor::phrase(Deck::A, "drop", 2.0);
        assert_eq!(anchor.marker(), Some("drop"));
        assert_eq!(anchor.deck(), Deck::A);
        assert!((anchor.bar_offset() - 2.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_macro_error_carries_its_message() {
        let error = MacroError::InvalidTempo { bpm: 0.0 };
        assert!(error.to_string().contains("greater than zero"));
    }

    #[test]
    fn a_macro_error_converts_into_the_project_error() {
        let error: phairdj_core::Error = MacroError::EmptyChannel.into();
        assert!(error.to_string().contains("channel"));
    }
}
